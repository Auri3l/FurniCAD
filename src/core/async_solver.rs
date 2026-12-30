use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use super::cost_engine::build_manufacturing_bundle;
use super::material_resolver::{diagnose_project_materials, MaterialDiagnostic};
use super::types::*;

pub struct SolverRequest {
    pub rev: u64,
    pub project: ProjectRecord,
    pub materials: Vec<MaterialItem>,
    pub bands: Vec<EdgeBandItem>,
    pub hardware: Vec<HardwareItem>,
    pub settings: WorkshopSettings,
    pub nesting_mode: NestingMode,
}

pub struct SolverResponse {
    pub rev: u64,
    pub bundle: ManufacturingBundle,
    pub diagnostics: Vec<MaterialDiagnostic>,
}

/// Lock-free background worker thread for nesting, BOM, cost, and material diagnostics.
/// Automatically coalesces rapid burst submissions so only the latest revision is computed.
pub struct AsyncSolver {
    req_tx: Option<Sender<SolverRequest>>,
    resp_rx: Receiver<SolverResponse>,
}

impl Default for AsyncSolver {
    fn default() -> Self {
        Self::new()
    }
}

impl AsyncSolver {
    pub fn new() -> Self {
        let (req_tx, req_rx) = mpsc::channel::<SolverRequest>();
        let (resp_tx, resp_rx) = mpsc::channel::<SolverResponse>();

        let _ = thread::Builder::new()
            .name("furnicad-solver".into())
            .spawn(move || {
                while let Ok(mut latest) = req_rx.recv() {
                    // Drain any queued requests and keep only the newest revision.
                    while let Ok(newer) = req_rx.try_recv() {
                        if newer.rev >= latest.rev {
                            latest = newer;
                        }
                    }

                    let bundle = build_manufacturing_bundle(
                        &latest.project,
                        &latest.materials,
                        &latest.bands,
                        &latest.hardware,
                        &latest.settings,
                        latest.nesting_mode,
                    );
                    let diagnostics = diagnose_project_materials(
                        &latest.project.design,
                        &bundle,
                        &latest.materials,
                    );

                    if resp_tx
                        .send(SolverResponse {
                            rev: latest.rev,
                            bundle,
                            diagnostics,
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            });

        Self {
            req_tx: Some(req_tx),
            resp_rx,
        }
    }

    pub fn submit(&mut self, req: SolverRequest) {
        if let Some(tx) = &self.req_tx {
            let _ = tx.send(req);
        }
    }

    pub fn try_recv_latest(&self) -> Option<SolverResponse> {
        let mut latest: Option<SolverResponse> = None;
        while let Ok(resp) = self.resp_rx.try_recv() {
            match &latest {
                Some(prev) if prev.rev > resp.rev => {}
                _ => latest = Some(resp),
            }
        }
        latest
    }
}

impl Drop for AsyncSolver {
    fn drop(&mut self) {
        self.req_tx.take();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::cabinet_engine::create_cabinet_from_preset;
    use std::collections::HashMap;
    use std::time::{Duration, Instant};

    fn sample_solver_inputs() -> (
        ProjectRecord,
        Vec<MaterialItem>,
        Vec<EdgeBandItem>,
        Vec<HardwareItem>,
        WorkshopSettings,
    ) {
        let cab = create_cabinet_from_preset(
            "cab_async_1",
            CabinetCategory::Base,
            100.0,
            100.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        let design = RoomDesign {
            width: 3600.0,
            depth: 3000.0,
            height: 2700.0,
            collision_enabled: true,
            walls: vec![],
            fixtures: vec![],
            structures: vec![],
            cabinets: vec![cab],
            solids: vec![],
            imports: vec![],
            auto_trim: AutoTrimConfig::default(),
            material_snapshots: HashMap::new(),
            style_palette: ProjectStylePalette::default(),
        };
        let project = ProjectRecord {
            id: "prj_async".into(),
            code: "PRJ-ASYNC".into(),
            title: "Async Test".into(),
            account_id: String::new(),
            status: "taslak".into(),
            revision: 1,
            design,
            rooms: Vec::new(),
            active_room_idx: 0,
            profit_margin_pct: 30.0,
            vat_rate_pct: 20.0,
            labor_cost: 0.0,
            assembly_cost: 1000.0,
            delivery_cost: 500.0,
            extra_notes: String::new(),
            grand_total: 0.0,
            created_at: "2026-01-01".into(),
            updated_at: "2026-01-01".into(),
        };
        let mats = vec![
            MaterialItem {
                id: "mat_beyaz_sunta".into(),
                code: "S1".into(),
                name: "18mm Beyaz Suntalam".into(),
                category: "suntalam".into(),
                thickness: 18.0,
                sheet_width: 2100.0,
                sheet_height: 2800.0,
                purchase_price: 1200.0,
                sale_price: 1600.0,
                stock_qty: 20.0,
                min_stock_qty: 5.0,
                color: [232, 234, 238, 255],
                has_grain: false,
                currency: String::new(),
                texture_path: String::new(),
                tile_scale_mm: 600.0,
                gloss_level: 0.25,
                matched_edge_band_id: String::new(),
            },
            MaterialItem {
                id: "mat_antrasit_mdf".into(),
                code: "M1".into(),
                name: "18mm Antrasit MDF".into(),
                category: "mdf".into(),
                thickness: 18.0,
                sheet_width: 2100.0,
                sheet_height: 2800.0,
                purchase_price: 2000.0,
                sale_price: 2500.0,
                stock_qty: 15.0,
                min_stock_qty: 5.0,
                color: [60, 68, 80, 255],
                has_grain: false,
                currency: String::new(),
                texture_path: String::new(),
                tile_scale_mm: 600.0,
                gloss_level: 0.25,
                matched_edge_band_id: String::new(),
            },
            MaterialItem {
                id: "mat_arkalik_8".into(),
                code: "A8".into(),
                name: "8mm Arkalık".into(),
                category: "arkalik".into(),
                thickness: 8.0,
                sheet_width: 2100.0,
                sheet_height: 2800.0,
                purchase_price: 800.0,
                sale_price: 1000.0,
                stock_qty: 20.0,
                min_stock_qty: 5.0,
                color: [217, 220, 226, 255],
                has_grain: false,
                currency: String::new(),
                texture_path: String::new(),
                tile_scale_mm: 600.0,
                gloss_level: 0.25,
                matched_edge_band_id: String::new(),
            },
        ];
        let bands = vec![EdgeBandItem {
            id: "band_antrasit_08".into(),
            code: "PVC-08".into(),
            name: "0.8mm Antrasit".into(),
            thickness: 0.8,
            width_mm: 22.0,
            purchase_price_per_m: 9.0,
            sale_price_per_m: 15.0,
            stock_meters: 300.0,
            min_stock_meters: 50.0,
            color: [51, 65, 85, 255],
        }];
        let hw = vec![];
        let settings = WorkshopSettings {
            company_name: "Test Atolye".into(),
            tax_office: String::new(),
            tax_number: String::new(),
            phone: String::new(),
            email: String::new(),
            address: String::new(),
            default_vat_rate: 20.0,
            default_profit_margin: 30.0,
            default_labor_per_m2: 200.0,
            default_assembly_fee: 1000.0,
            default_delivery_fee: 500.0,
            default_saw_kerf: 4.0,
            default_cnc_bit_dia: 8.0,
            default_trim_margin: 10.0,
            currency: "TL".into(),
            fx_eur_try: 37.5,
            fx_usd_try: 35.0,
        };
        (project, mats, bands, hw, settings)
    }

    #[test]
    fn test_async_solver_computes_bundle_and_coalesces_burst() {
        let (project, mats, bands, hw, settings) = sample_solver_inputs();
        let mut solver = AsyncSolver::new();

        // Submit a burst of 6 revisions rapidly; latest rev=6 must arrive and win.
        for rev in 1..=6u64 {
            let mut prj = project.clone();
            prj.design.cabinets[0].width = 600.0 + (rev as f32) * 50.0;
            solver.submit(SolverRequest {
                rev,
                project: prj,
                materials: mats.clone(),
                bands: bands.clone(),
                hardware: hw.clone(),
                settings: settings.clone(),
                nesting_mode: NestingMode::MaxRects,
            });
        }

        let deadline = Instant::now() + Duration::from_secs(5);
        let mut final_resp: Option<SolverResponse> = None;
        while Instant::now() < deadline {
            if let Some(resp) = solver.try_recv_latest() {
                if resp.rev == 6 {
                    final_resp = Some(resp);
                    break;
                }
            }
            thread::sleep(Duration::from_millis(10));
        }

        let resp = final_resp.expect("AsyncSolver did not deliver rev 6 in time");
        assert_eq!(resp.rev, 6);
        assert!(!resp.bundle.parts.is_empty());
        assert!(resp.bundle.cost.grand_total > 0.0);
        assert!(resp.diagnostics.is_empty());
    }
}
