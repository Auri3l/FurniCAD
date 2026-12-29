#![cfg_attr(not(test), allow(dead_code))]

use super::types::ProjectRecord;
use std::fmt::Write;

/// Formats a string safely for STEP ISO-10303-21 IFC single-quoted literals.
fn ifc_str(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '\'' => out.push_str("''"),
            '\\' => out.push_str("\\\\"),
            '\r' | '\n' => out.push(' '),
            c if c.is_ascii() => out.push(c),
            'ç' => out.push('c'),
            'Ç' => out.push('C'),
            'ğ' => out.push('g'),
            'Ğ' => out.push('G'),
            'ı' => out.push('i'),
            'İ' => out.push('I'),
            'ö' => out.push('o'),
            'Ö' => out.push('O'),
            'ş' => out.push('s'),
            'Ş' => out.push('S'),
            'ü' => out.push('u'),
            'Ü' => out.push('U'),
            _ => out.push('_'),
        }
    }
    out
}

/// Generates a deterministic 22-character IFC base64 GlobalId from a seed string.
fn ifc_guid(seed: &str) -> String {
    const TABLE: &[u8; 64] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz_$";
    let mut h1: u64 = 0xcbf29ce484222325;
    let mut h2: u64 = 0x84222325cbf29ce4;
    for (i, &b) in seed.as_bytes().iter().enumerate() {
        h1 ^= b as u64;
        h1 = h1.wrapping_mul(0x100000001b3);
        h2 ^= (b as u64).wrapping_add(i as u64 * 31);
        h2 = h2.wrapping_mul(0x100000001b3);
    }
    let mut val = ((h1 as u128) << 64) | (h2 as u128);
    let mut out = String::with_capacity(22);
    for idx in 0..22 {
        let bits = if idx == 0 {
            (val & 0x3) as usize
        } else {
            (val & 0x3f) as usize
        };
        out.push(TABLE[bits] as char);
        val >>= 6;
    }
    out
}

struct StepWriter {
    next_id: usize,
    body: String,
}

impl StepWriter {
    fn new() -> Self {
        Self {
            next_id: 1,
            body: String::with_capacity(16384),
        }
    }

    fn emit(&mut self, entity: &str) -> usize {
        let id = self.next_id;
        self.next_id += 1;
        let _ = writeln!(self.body, "#{}={};", id, entity);
        id
    }
}

/// Exports the active project's room walls and parametric cabinets into a standards-compliant
/// STEP ISO-10303-21 IFC2X3 BIM file (millimetre units, Z-up architectural coordinates).
pub fn export_room_ifc(project: &ProjectRecord) -> String {
    let mut w = StepWriter::new();

    // Ownership & Application metadata
    let person_id = w.emit("IFCPERSON($,'FurniCAD','Architect',$,$,$,$,$)");
    let org_id = w.emit("IFCORGANIZATION($,'FurniCAD','FurniCAD Workshop CAD/BIM',$,$)");
    let po_id = w.emit(&format!("IFCPERSONANDORGANIZATION(#{},#{},$)", person_id, org_id));
    let app_id = w.emit(&format!(
        "IFCAPPLICATION(#{},'5.0.0','FurniCAD AtolyeCAD','FURNICAD')",
        org_id
    ));
    let ts = chrono::Utc::now().timestamp();
    let owner_id = w.emit(&format!(
        "IFCOWNERHISTORY(#{},#{},$,.ADDED.,$,$,$,{})",
        po_id, app_id, ts
    ));

    // Units (Millimetres, Square Metres, Cubic Metres, Radians)
    let len_unit = w.emit("IFCSIUNIT(*,.LENGTHUNIT.,.MILLI.,.METRE.)");
    let area_unit = w.emit("IFCSIUNIT(*,.AREAUNIT.,$,.SQUARE_METRE.)");
    let vol_unit = w.emit("IFCSIUNIT(*,.VOLUMEUNIT.,$,.CUBIC_METRE.)");
    let ang_unit = w.emit("IFCSIUNIT(*,.PLANEANGLEUNIT.,$,.RADIAN.)");
    let units_id = w.emit(&format!(
        "IFCUNITASSIGNMENT((#{},#{},#{},#{}))",
        len_unit, area_unit, vol_unit, ang_unit
    ));

    // Shared World Coordinate System (Z-up)
    let origin_pt = w.emit("IFCCARTESIANPOINT((0.,0.,0.))");
    let dir_z = w.emit("IFCDIRECTION((0.,0.,1.))");
    let dir_x = w.emit("IFCDIRECTION((1.,0.,0.))");
    let world_axis = w.emit(&format!(
        "IFCAXIS2PLACEMENT3D(#{},#{},#{})",
        origin_pt, dir_z, dir_x
    ));
    let geom_ctx = w.emit(&format!(
        "IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-05,#{},$)",
        world_axis
    ));
    let body_subctx = w.emit(&format!(
        "IFCGEOMETRICREPRESENTATIONSUBCONTEXT('Body','Model',*,*,*,*,#{},$,.MODEL_VIEW.,$)",
        geom_ctx
    ));

    // Spatial hierarchy: Project -> Site -> Building -> BuildingStorey
    let prj_guid = ifc_guid(&format!("PRJ:{}", project.id));
    let site_guid = ifc_guid(&format!("SITE:{}", project.id));
    let bldg_guid = ifc_guid(&format!("BLDG:{}", project.id));
    let storey_guid = ifc_guid(&format!("STOREY:{}", project.id));

    let prj_id = w.emit(&format!(
        "IFCPROJECT('{}',#{},'{}','{}',$,$,$,(#{}),#{})",
        prj_guid,
        owner_id,
        ifc_str(&project.code),
        ifc_str(&project.title),
        geom_ctx,
        units_id
    ));

    let site_place = w.emit(&format!("IFCLOCALPLACEMENT($,#{})", world_axis));
    let site_id = w.emit(&format!(
        "IFCSITE('{}',#{},'Site','FurniCAD Site',$,#{},$,$,.ELEMENT.,$,$,$,$,$)",
        site_guid, owner_id, site_place
    ));

    let bldg_place = w.emit(&format!("IFCLOCALPLACEMENT(#{},#{})", site_place, world_axis));
    let bldg_id = w.emit(&format!(
        "IFCBUILDING('{}',#{},'Building','{}',$,#{},$,$,.ELEMENT.,$,$,$)",
        bldg_guid,
        owner_id,
        ifc_str(&project.title),
        bldg_place
    ));

    let storey_place = w.emit(&format!("IFCLOCALPLACEMENT(#{},#{})", bldg_place, world_axis));
    let storey_id = w.emit(&format!(
        "IFCBUILDINGSTOREY('{}',#{},'Ground Floor','Room {:.0}x{:.0}x{:.0}mm',$,#{},$,$,.ELEMENT.,0.)",
        storey_guid,
        owner_id,
        project.design.width,
        project.design.depth,
        project.design.height,
        storey_place
    ));

    // Spatial Aggregation Relations
    w.emit(&format!(
        "IFCRELAGGREGATES('{}',#{},'ProjectToSite',$,#{},(#{}))",
        ifc_guid(&format!("REL_PS:{}", project.id)),
        owner_id,
        prj_id,
        site_id
    ));
    w.emit(&format!(
        "IFCRELAGGREGATES('{}',#{},'SiteToBuilding',$,#{},(#{}))",
        ifc_guid(&format!("REL_SB:{}", project.id)),
        owner_id,
        site_id,
        bldg_id
    ));
    w.emit(&format!(
        "IFCRELAGGREGATES('{}',#{},'BuildingToStorey',$,#{},(#{}))",
        ifc_guid(&format!("REL_BS:{}", project.id)),
        owner_id,
        bldg_id,
        storey_id
    ));

    let origin_2d = w.emit("IFCCARTESIANPOINT((0.,0.))");
    let dir_2d_x = w.emit("IFCDIRECTION((1.,0.))");
    let prof_axis_2d = w.emit(&format!("IFCAXIS2PLACEMENT2D(#{},#{})", origin_2d, dir_2d_x));

    let mut contained_elements: Vec<usize> = Vec::new();

    // Emit IFCWALLSTANDARDCASE for every room wall
    for (idx, wall) in project.design.walls.iter().enumerate() {
        let dx = wall.x2 - wall.x1;
        let dy = wall.y2 - wall.y1;
        let length = dx.hypot(dy);
        if length < 1.0 {
            continue;
        }
        let ux = dx / length;
        let uy = dy / length;
        let mid_x = (wall.x1 + wall.x2) * 0.5;
        let mid_y = (wall.y1 + wall.y2) * 0.5;
        let thickness = wall.thickness.max(40.0);
        let height = wall.height.max(100.0);

        let pt = w.emit(&format!("IFCCARTESIANPOINT(({:.2},{:.2},0.))", mid_x, mid_y));
        let ref_dir = w.emit(&format!("IFCDIRECTION(({:.6},{:.6},0.))", ux, uy));
        let axis = w.emit(&format!("IFCAXIS2PLACEMENT3D(#{},#{},#{})", pt, dir_z, ref_dir));
        let place = w.emit(&format!("IFCLOCALPLACEMENT(#{},#{})", storey_place, axis));

        let profile = w.emit(&format!(
            "IFCRECTANGLEPROFILEDEF(.AREA.,'WallProfile',#{},{:.2},{:.2})",
            prof_axis_2d, length, thickness
        ));
        let solid = w.emit(&format!(
            "IFCEXTRUDEDAREASOLID(#{},#{},#{},{:.2})",
            profile, world_axis, dir_z, height
        ));
        let shape_rep = w.emit(&format!(
            "IFCSHAPEREPRESENTATION(#{},'Body','SweptSolid',(#{}))",
            body_subctx, solid
        ));
        let prod_shape = w.emit(&format!("IFCPRODUCTDEFINITIONSHAPE($,$,(#{}))", shape_rep));

        let wall_guid = ifc_guid(&format!("WALL:{}:{}", project.id, wall.id));
        let wall_name = format!("Wall_{}", idx + 1);
        let wall_desc = format!("L={:.0}mm H={:.0}mm T={:.0}mm", length, height, thickness);
        let wall_ent = w.emit(&format!(
            "IFCWALLSTANDARDCASE('{}',#{},'{}','{}','Wall',#{},#{},'{}')",
            wall_guid,
            owner_id,
            ifc_str(&wall_name),
            ifc_str(&wall_desc),
            place,
            prod_shape,
            ifc_str(&wall.id)
        ));
        contained_elements.push(wall_ent);
    }

    // Emit IFCFURNISHINGELEMENT for every cabinet module
    for (idx, cab) in project.design.cabinets.iter().enumerate() {
        let rad = cab.rotation_y.to_radians();
        let c = rad.cos();
        let s = rad.sin();
        // FurniCAD XZ floor maps to IFC XY plane: local +X -> (cos, -sin), local +Z -> (sin, cos)
        let local_cx = cab.width * 0.5;
        let local_cz = cab.depth * 0.5;
        let world_x = cab.x + local_cx * c + local_cz * s;
        let world_y = cab.z - local_cx * s + local_cz * c;
        let world_z = cab.y;

        let pt = w.emit(&format!(
            "IFCCARTESIANPOINT(({:.2},{:.2},{:.2}))",
            world_x, world_y, world_z
        ));
        let ref_dir = w.emit(&format!("IFCDIRECTION(({:.6},{:.6},0.))", c, -s));
        let axis = w.emit(&format!("IFCAXIS2PLACEMENT3D(#{},#{},#{})", pt, dir_z, ref_dir));
        let place = w.emit(&format!("IFCLOCALPLACEMENT(#{},#{})", storey_place, axis));

        let profile = w.emit(&format!(
            "IFCRECTANGLEPROFILEDEF(.AREA.,'CabinetFootprint',#{},{:.2},{:.2})",
            prof_axis_2d,
            cab.width.max(10.0),
            cab.depth.max(10.0)
        ));
        let solid = w.emit(&format!(
            "IFCEXTRUDEDAREASOLID(#{},#{},#{},{:.2})",
            profile,
            world_axis,
            dir_z,
            cab.height.max(10.0)
        ));
        let shape_rep = w.emit(&format!(
            "IFCSHAPEREPRESENTATION(#{},'Body','SweptSolid',(#{}))",
            body_subctx, solid
        ));
        let prod_shape = w.emit(&format!("IFCPRODUCTDEFINITIONSHAPE($,$,(#{}))", shape_rep));

        let cab_guid = ifc_guid(&format!("CAB:{}:{}", project.id, cab.id));
        let cab_desc = format!(
            "{:?} {:.0}x{:.0}x{:.0}mm | Body={} Front={}",
            cab.category, cab.width, cab.height, cab.depth, cab.body_material_id, cab.front_material_id
        );
        let tag = format!("M{:02}_{}", idx + 1, cab.id);
        let cab_ent = w.emit(&format!(
            "IFCFURNISHINGELEMENT('{}',#{},'{}','{}','Cabinet',#{},#{},'{}')",
            cab_guid,
            owner_id,
            ifc_str(&cab.name),
            ifc_str(&cab_desc),
            place,
            prod_shape,
            ifc_str(&tag)
        ));
        contained_elements.push(cab_ent);
    }

    if !contained_elements.is_empty() {
        let refs: Vec<String> = contained_elements.iter().map(|id| format!("#{}", id)).collect();
        w.emit(&format!(
            "IFCRELCONTAINEDINSPATIALSTRUCTURE('{}',#{},'StoreyContents',$,({}),#{})",
            ifc_guid(&format!("REL_CONTAIN:{}", project.id)),
            owner_id,
            refs.join(","),
            storey_id
        ));
    }

    let now_iso = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S").to_string();
    let mut out = String::with_capacity(w.body.len() + 512);
    let _ = writeln!(out, "ISO-10303-21;");
    let _ = writeln!(out, "HEADER;");
    let _ = writeln!(out, "FILE_DESCRIPTION(('ViewDefinition [CoordinationView]'),'2;1');");
    let _ = writeln!(
        out,
        "FILE_NAME('{}.ifc','{}',('FurniCAD'),('FurniCAD Workshop'),'FurniCAD v5.0','FurniCAD IFC Exporter','');",
        ifc_str(&project.code),
        now_iso
    );
    let _ = writeln!(out, "FILE_SCHEMA(('IFC2X3'));");
    let _ = writeln!(out, "ENDSEC;");
    let _ = writeln!(out, "DATA;");
    out.push_str(&w.body);
    let _ = writeln!(out, "ENDSEC;");
    let _ = writeln!(out, "END-ISO-10303-21;");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::types::gen_id;
    use crate::db::database::AppDatabase;

    #[test]
    fn test_export_room_ifc_step_structure_and_entities() {
        let tmp_db = std::env::temp_dir().join(format!("atolye_ifc_{}.sqlite", gen_id("db")));
        let db = AppDatabase::open(&tmp_db.to_string_lossy()).expect("open db");
        let prj = &db.projects[0];

        let ifc = export_room_ifc(prj);
        assert!(ifc.starts_with("ISO-10303-21;"));
        assert!(ifc.contains("HEADER;"));
        assert!(ifc.contains("FILE_SCHEMA(('IFC2X3'));"));
        assert!(ifc.contains("DATA;"));
        assert!(ifc.contains("IFCPROJECT("));
        assert!(ifc.contains("IFCSITE("));
        assert!(ifc.contains("IFCBUILDING("));
        assert!(ifc.contains("IFCBUILDINGSTOREY("));
        assert!(ifc.contains("IFCRELCONTAINEDINSPATIALSTRUCTURE("));
        assert!(ifc.trim_end().ends_with("END-ISO-10303-21;"));

        let wall_count = ifc.matches("IFCWALLSTANDARDCASE(").count();
        let cab_count = ifc.matches("IFCFURNISHINGELEMENT(").count();
        assert_eq!(wall_count, prj.design.walls.len());
        assert_eq!(cab_count, prj.design.cabinets.len());
        assert!(wall_count >= 3, "demo U-room has at least 3 walls");
        assert!(cab_count >= 5, "demo kitchen has multiple cabinets");

        let _ = std::fs::remove_file(&tmp_db);
    }
}
