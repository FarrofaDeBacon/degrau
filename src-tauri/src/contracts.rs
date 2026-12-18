use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy)]
pub struct CommandDef {
    pub name: &'static str,
    pub has_return_value: bool,
}

pub const COMMAND_REGISTRY: &[CommandDef] = &[
    CommandDef {
        name: "get_app_status",
        has_return_value: true,
    },
    CommandDef {
        name: "get_setting",
        has_return_value: true,
    },
    CommandDef {
        name: "set_setting",
        has_return_value: true,
    },
    CommandDef {
        name: "list_students",
        has_return_value: true,
    },
    CommandDef {
        name: "create_student",
        has_return_value: true,
    },
    CommandDef {
        name: "update_student",
        has_return_value: true,
    },
    CommandDef {
        name: "archive_student",
        has_return_value: false,
    },
    CommandDef {
        name: "get_current_student",
        has_return_value: true,
    },
    CommandDef {
        name: "set_current_student",
        has_return_value: true,
    },
    CommandDef {
        name: "get_progress",
        has_return_value: true,
    },
    CommandDef {
        name: "start_block",
        has_return_value: true,
    },
    CommandDef {
        name: "submit_block",
        has_return_value: true,
    },
    CommandDef {
        name: "start_placement",
        has_return_value: true,
    },
    CommandDef {
        name: "placement_answer",
        has_return_value: true,
    },
    CommandDef {
        name: "abort_placement",
        has_return_value: false,
    },
    CommandDef {
        name: "get_daily_plan",
        has_return_value: true,
    },
    CommandDef {
        name: "set_daily_block_count",
        has_return_value: true,
    },
    CommandDef {
        name: "create_worksheets",
        has_return_value: true,
    },
    CommandDef {
        name: "create_placement_worksheet",
        has_return_value: true,
    },
    CommandDef {
        name: "list_worksheets",
        has_return_value: true,
    },
    CommandDef {
        name: "get_worksheet_for_print",
        has_return_value: true,
    },
    CommandDef {
        name: "get_answer_key",
        has_return_value: true,
    },
    CommandDef {
        name: "mark_worksheet_printed",
        has_return_value: true,
    },
    CommandDef {
        name: "grade_worksheet",
        has_return_value: true,
    },
    CommandDef {
        name: "grade_placement_worksheet",
        has_return_value: true,
    },
    CommandDef {
        name: "get_placement_result",
        has_return_value: true,
    },
    CommandDef {
        name: "get_paper_plan",
        has_return_value: true,
    },
    CommandDef {
        name: "prepare_today_sheets",
        has_return_value: true,
    },
    CommandDef {
        name: "set_track_sheets_per_day",
        has_return_value: true,
    },
    CommandDef {
        name: "get_pdf_export_folder",
        has_return_value: true,
    },
    CommandDef {
        name: "choose_pdf_export_folder",
        has_return_value: true,
    },
    CommandDef {
        name: "export_worksheet_pdfs",
        has_return_value: true,
    },
    CommandDef {
        name: "export_backup",
        has_return_value: true,
    },
    CommandDef {
        name: "pick_backup_to_restore",
        has_return_value: true,
    },
    CommandDef {
        name: "restore_backup",
        has_return_value: true,
    },
    CommandDef {
        name: "get_backup_status",
        has_return_value: true,
    },
    CommandDef {
        name: "get_storage_info",
        has_return_value: true,
    },
    CommandDef {
        name: "ack_restore_notice",
        has_return_value: false,
    },
    CommandDef {
        name: "get_panel_status",
        has_return_value: true,
    },
    CommandDef {
        name: "setup_parent_pin",
        has_return_value: true,
    },
    CommandDef {
        name: "unlock_parent_panel",
        has_return_value: true,
    },
    CommandDef {
        name: "lock_parent_panel",
        has_return_value: false,
    },
    CommandDef {
        name: "change_parent_pin",
        has_return_value: true,
    },
    CommandDef {
        name: "reset_parent_pin",
        has_return_value: true,
    },
    CommandDef {
        name: "list_panel_students",
        has_return_value: true,
    },
    CommandDef {
        name: "get_student_overview",
        has_return_value: true,
    },
    CommandDef {
        name: "get_daily_activity",
        has_return_value: true,
    },
    CommandDef {
        name: "get_streaks",
        has_return_value: true,
    },
    CommandDef {
        name: "get_common_errors",
        has_return_value: true,
    },
    CommandDef {
        name: "get_block_history",
        has_return_value: true,
    },
    CommandDef {
        name: "get_block_detail",
        has_return_value: true,
    },
    CommandDef {
        name: "get_student_pace",
        has_return_value: true,
    },
    CommandDef {
        name: "set_student_pace",
        has_return_value: true,
    },
    CommandDef {
        name: "get_support_info",
        has_return_value: true,
    },
    CommandDef {
        name: "list_track_catalog",
        has_return_value: true,
    },
    CommandDef {
        name: "get_track_status",
        has_return_value: true,
    },
    CommandDef {
        name: "set_track_unlocked",
        has_return_value: true,
    },
    CommandDef {
        name: "mark_stage_intro_seen",
        has_return_value: false,
    },
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ContractFixture {
    pub command: String,
    pub has_return_value: bool,
    pub sample_output: serde_json::Value,
    pub sample_errors: BTreeMap<String, String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use degrau_core::{
        AnswerKey, AppStatus, BackupCandidate, BackupResult, BackupStatus, BlockDetailAttempt,
        BlockHistoryPage, CommonErrorsReport, DailyActivityDay, DailyPlan, GradedWorksheetResult,
        PanelStatus, PanelStudent, PanelUnlockResult, PdfExportResult, PinResetResult,
        PinSetupResult, PlacementResult, PlacementResultDetail, PlacementStep, PrintableWorksheet,
        RestoreStaged, Setting, StartedBlock, StorageInfo, StreakSummary, Student,
        StudentOverviewReport, StudentProgressOverview, SubmittedBlock, SupportInfo, TrackInfo,
        TrackStatusItem, WorksheetSummary,
    };
    use std::collections::HashSet;
    use std::path::PathBuf;

    fn fixtures_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("src")
            .join("lib")
            .join("data")
            .join("fixtures")
            .join("contracts")
    }

    #[test]
    fn all_registered_commands_have_valid_json_fixtures() {
        let dir = fixtures_dir();
        assert!(
            dir.exists(),
            "Diretório de fixtures de contrato não encontrado: {}",
            dir.display()
        );

        let mut expected_files = HashSet::new();
        for def in COMMAND_REGISTRY {
            let file_name = format!("{}.json", def.name);
            expected_files.insert(file_name.clone());

            let path = dir.join(&file_name);
            assert!(
                path.exists(),
                "Fixture ausente para comando registrado '{}': {}",
                def.name,
                path.display()
            );

            let raw = std::fs::read_to_string(&path).expect("Falha ao ler fixture JSON");
            let fixture: ContractFixture =
                serde_json::from_str(&raw).expect("Fixture JSON inválida");

            assert_eq!(fixture.command, def.name);
            assert_eq!(fixture.has_return_value, def.has_return_value);

            match def.name {
                "get_app_status" => {
                    let parsed: AppStatus = serde_json::from_value(fixture.sample_output)
                        .expect("sample_output de get_app_status deve desserializar em AppStatus");
                    assert!(parsed.database_ready);
                }
                "get_setting" => {
                    let parsed: Option<Setting> = serde_json::from_value(fixture.sample_output)
                        .expect(
                            "sample_output de get_setting deve desserializar em Option<Setting>",
                        );
                    assert!(parsed.is_some());
                }
                "set_setting" => {
                    let parsed: Setting = serde_json::from_value(fixture.sample_output)
                        .expect("sample_output de set_setting deve desserializar em Setting");
                    assert!(!parsed.setting_key.is_empty());
                }
                "list_students" => {
                    let parsed: Vec<Student> = serde_json::from_value(fixture.sample_output)
                        .expect(
                            "sample_output de list_students deve desserializar em Vec<Student>",
                        );
                    assert!(!parsed.is_empty());
                }
                "create_student" | "update_student" | "set_current_student" => {
                    let parsed: Student = serde_json::from_value(fixture.sample_output)
                        .expect("sample_output deve desserializar em Student");
                    assert!(!parsed.name.is_empty());
                }
                "get_current_student" => {
                    let parsed: Option<Student> = serde_json::from_value(fixture.sample_output)
                        .expect("sample_output de get_current_student deve desserializar em Option<Student>");
                    assert!(parsed.is_some());
                }
                "archive_student"
                | "abort_placement"
                | "ack_restore_notice"
                | "lock_parent_panel"
                | "mark_stage_intro_seen" => {
                    assert!(fixture.sample_output.is_null());
                }
                "get_progress" => {
                    let parsed: StudentProgressOverview =
                        serde_json::from_value(fixture.sample_output).expect(
                            "sample_output de get_progress deve desserializar em StudentProgressOverview",
                        );
                    assert_eq!(parsed.tracks.len(), 9);
                }
                "start_block" => {
                    let raw_output =
                        serde_json::to_string(&fixture.sample_output).expect("serialize");
                    assert!(
                        !raw_output.contains("\"answer\"") && !raw_output.contains("error_tags"),
                        "Fixture de start_block não pode expor gabarito nem tags"
                    );
                    let parsed: StartedBlock = serde_json::from_value(fixture.sample_output)
                        .expect("sample_output de start_block deve desserializar em StartedBlock");
                    assert_eq!(parsed.question_count, 20);
                }
                "submit_block" => {
                    let parsed: SubmittedBlock = serde_json::from_value(fixture.sample_output)
                        .expect(
                            "sample_output de submit_block deve desserializar em SubmittedBlock",
                        );
                    assert_eq!(parsed.evaluation.goal_seconds, 12);
                }
                "start_placement" => {
                    let raw_output =
                        serde_json::to_string(&fixture.sample_output).expect("serialize");
                    assert!(
                        !raw_output.contains("\"answer\"")
                            && !raw_output.contains("stage_id")
                            && !raw_output.contains("error_tags"),
                        "Fixture de start_placement não pode expor etapa, gabarito nem tags"
                    );
                    let parsed: PlacementStep = serde_json::from_value(fixture.sample_output)
                        .expect(
                            "sample_output de start_placement deve desserializar em PlacementStep",
                        );
                    assert!(matches!(parsed, PlacementStep::InProgress { .. }));
                }
                "placement_answer" => {
                    let parsed: PlacementStep = serde_json::from_value(fixture.sample_output)
                        .expect(
                            "sample_output de placement_answer deve desserializar em PlacementStep",
                        );
                    assert!(matches!(parsed, PlacementStep::Finished { .. }));
                }
                "get_daily_plan" => {
                    let parsed: DailyPlan = serde_json::from_value(fixture.sample_output)
                        .expect("sample_output de get_daily_plan deve desserializar em DailyPlan");
                    assert_eq!(parsed.tracks.len(), 9);
                }
                "set_daily_block_count" => {
                    let parsed: u32 = serde_json::from_value(fixture.sample_output)
                        .expect("sample_output de set_daily_block_count deve desserializar em u32");
                    assert!(parsed == 2 || parsed == 3);
                }
                "create_worksheets" | "list_worksheets" => {
                    let parsed: Vec<WorksheetSummary> =
                        serde_json::from_value(fixture.sample_output)
                            .expect("sample_output deve desserializar em Vec<WorksheetSummary>");
                    assert!(!parsed.is_empty());
                }
                "create_placement_worksheet" | "mark_worksheet_printed" => {
                    let parsed: WorksheetSummary = serde_json::from_value(fixture.sample_output)
                        .expect("sample_output deve desserializar em WorksheetSummary");
                    assert!(parsed.short_code.starts_with("F-"));
                }
                "get_worksheet_for_print" => {
                    let raw_output =
                        serde_json::to_string(&fixture.sample_output).expect("serialize");
                    assert!(
                        !raw_output.contains("\"answer\"")
                            && !raw_output.contains("expected_display")
                            && !raw_output.contains("error_tags"),
                        "Fixture de get_worksheet_for_print não pode expor gabarito nem tags"
                    );
                    let parsed: PrintableWorksheet = serde_json::from_value(fixture.sample_output)
                        .expect("sample_output de get_worksheet_for_print deve desserializar em PrintableWorksheet");
                    assert!(!parsed.questions.is_empty());
                }
                "get_answer_key" => {
                    let parsed: AnswerKey = serde_json::from_value(fixture.sample_output)
                        .expect("sample_output de get_answer_key deve desserializar em AnswerKey");
                    assert!(!parsed.items.is_empty());
                }
                "grade_worksheet" => {
                    let parsed: GradedWorksheetResult =
                        serde_json::from_value(fixture.sample_output).expect(
                            "sample_output de grade_worksheet deve desserializar em GradedWorksheetResult",
                        );
                    assert!(parsed.short_code.starts_with("F-"));
                }
                "grade_placement_worksheet" => {
                    let parsed: PlacementResult = serde_json::from_value(fixture.sample_output)
                        .expect("sample_output de grade_placement_worksheet deve desserializar em PlacementResult");
                    assert!(parsed.questions_asked > 0);
                }
                "get_placement_result" => {
                    let parsed: PlacementResultDetail = serde_json::from_value(
                        fixture.sample_output,
                    )
                    .expect(
                        "sample_output de get_placement_result deve desserializar em PlacementResultDetail",
                    );
                    assert!(parsed.short_code.starts_with("F-"));
                    assert!(parsed.details_available);
                    assert!(!parsed.stages.is_empty());
                }
                "get_pdf_export_folder" | "choose_pdf_export_folder" => {
                    let parsed: Option<String> = serde_json::from_value(fixture.sample_output)
                        .expect("sample_output de pasta PDF deve desserializar em Option<String>");
                    assert!(parsed.is_some());
                }
                "export_worksheet_pdfs" => {
                    let parsed: Option<PdfExportResult> =
                        serde_json::from_value(fixture.sample_output).expect(
                            "sample_output de export_worksheet_pdfs deve desserializar em Option<PdfExportResult>",
                        );
                    let res = parsed.expect("sample_output deve conter PdfExportResult");
                    assert!(!res.folder.is_empty());
                    assert!(!res.files.is_empty());
                    assert!(res.files[0].file_name.ends_with(".pdf"));
                }
                "export_backup" => {
                    let raw_output =
                        serde_json::to_string(&fixture.sample_output).expect("serialize");
                    assert!(
                        !raw_output.contains(":\\") && !raw_output.contains('/'),
                        "Fixture de export_backup não pode expor caminho completo de arquivo"
                    );
                    let parsed: Option<BackupResult> = serde_json::from_value(
                        fixture.sample_output,
                    )
                    .expect(
                        "sample_output de export_backup deve desserializar em Option<BackupResult>",
                    );
                    assert!(parsed.is_some());
                }
                "pick_backup_to_restore" => {
                    let raw_output =
                        serde_json::to_string(&fixture.sample_output).expect("serialize");
                    assert!(
                        !raw_output.contains(":\\") && !raw_output.contains("path"),
                        "Fixture de pick_backup_to_restore não pode expor caminho de arquivo"
                    );
                    let parsed: Option<BackupCandidate> =
                        serde_json::from_value(fixture.sample_output).expect(
                            "sample_output de pick_backup_to_restore deve desserializar em Option<BackupCandidate>",
                        );
                    assert!(parsed.is_some());
                }
                "restore_backup" => {
                    let parsed: RestoreStaged = serde_json::from_value(fixture.sample_output)
                        .expect(
                            "sample_output de restore_backup deve desserializar em RestoreStaged",
                        );
                    assert!(parsed.staged);
                }
                "get_backup_status" => {
                    let parsed: BackupStatus = serde_json::from_value(fixture.sample_output)
                        .expect(
                            "sample_output de get_backup_status deve desserializar em BackupStatus",
                        );
                    assert!(parsed.last_backup_at.is_some());
                }
                "get_storage_info" => {
                    let parsed: StorageInfo = serde_json::from_value(fixture.sample_output).expect(
                        "sample_output de get_storage_info deve desserializar em StorageInfo",
                    );
                    assert!(!parsed.app_version.is_empty());
                    assert!(
                        parsed.channel == "prod" || parsed.channel == "test",
                        "StorageInfo.channel deve ser 'prod' ou 'test'"
                    );
                }
                "get_panel_status" => {
                    let raw_output =
                        serde_json::to_string(&fixture.sample_output).expect("serialize");
                    assert!(
                        !raw_output.contains("$argon2") && !raw_output.contains("pin_hash"),
                        "Fixture de get_panel_status não pode expor hash de PIN"
                    );
                    let parsed: PanelStatus = serde_json::from_value(fixture.sample_output).expect(
                        "sample_output de get_panel_status deve desserializar em PanelStatus",
                    );
                    assert!(parsed.pin_configured);
                }
                "setup_parent_pin" | "change_parent_pin" => {
                    let raw_output =
                        serde_json::to_string(&fixture.sample_output).expect("serialize");
                    assert!(
                        !raw_output.contains("$argon2") && !raw_output.contains("pin_hash"),
                        "Fixture de PIN não pode expor hash"
                    );
                    let parsed: PinSetupResult = serde_json::from_value(fixture.sample_output)
                        .expect("sample_output deve desserializar em PinSetupResult");
                    assert_eq!(parsed.recovery_code.len(), 14);
                }
                "unlock_parent_panel" => {
                    let parsed: PanelUnlockResult = serde_json::from_value(fixture.sample_output)
                        .expect("sample_output de unlock_parent_panel deve desserializar em PanelUnlockResult");
                    assert!(!parsed.token.is_empty());
                    assert_eq!(parsed.idle_timeout_seconds, 600);
                }
                "reset_parent_pin" => {
                    let parsed: PinResetResult = serde_json::from_value(fixture.sample_output)
                        .expect(
                        "sample_output de reset_parent_pin deve desserializar em PinResetResult",
                    );
                    assert_eq!(parsed.recovery_code.len(), 14);
                    assert!(!parsed.token.is_empty());
                }
                "list_panel_students" => {
                    let parsed: Vec<PanelStudent> = serde_json::from_value(fixture.sample_output)
                        .expect("sample_output de list_panel_students deve desserializar em Vec<PanelStudent>");
                    assert!(!parsed.is_empty());
                }
                "get_student_overview" => {
                    let parsed: StudentOverviewReport = serde_json::from_value(fixture.sample_output)
                        .expect("sample_output de get_student_overview deve desserializar em StudentOverviewReport");
                    assert_eq!(parsed.tracks.len(), 9);
                }
                "get_daily_activity" => {
                    let parsed: Vec<DailyActivityDay> = serde_json::from_value(fixture.sample_output)
                        .expect("sample_output de get_daily_activity deve desserializar em Vec<DailyActivityDay>");
                    assert!(!parsed.is_empty());
                }
                "get_streaks" => {
                    let parsed: StreakSummary = serde_json::from_value(fixture.sample_output)
                        .expect("sample_output de get_streaks deve desserializar em StreakSummary");
                    assert!(parsed.longest_streak_days >= parsed.current_streak_days);
                }
                "get_common_errors" => {
                    let parsed: CommonErrorsReport = serde_json::from_value(fixture.sample_output)
                        .expect("sample_output de get_common_errors deve desserializar em CommonErrorsReport");
                    assert!(parsed.total_errors > 0);
                }
                "get_block_history" => {
                    let parsed: BlockHistoryPage = serde_json::from_value(fixture.sample_output)
                        .expect(
                        "sample_output de get_block_history deve desserializar em BlockHistoryPage",
                    );
                    assert!(!parsed.items.is_empty());
                }
                "get_block_detail" => {
                    let parsed: Vec<BlockDetailAttempt> = serde_json::from_value(fixture.sample_output)
                        .expect("sample_output de get_block_detail deve desserializar em Vec<BlockDetailAttempt>");
                    assert!(!parsed.is_empty());
                }
                "get_student_pace" | "set_student_pace" => {
                    let parsed: u32 = serde_json::from_value(fixture.sample_output)
                        .expect("sample_output de ritmo deve desserializar em u32");
                    assert!(degrau_core::ALLOWED_PACE_PERCENTS.contains(&parsed));
                }
                "get_support_info" => {
                    let raw_output =
                        serde_json::to_string(&fixture.sample_output).expect("serialize");
                    assert!(
                        !raw_output.contains("$argon2") && !raw_output.contains("pin_hash"),
                        "Fixture de get_support_info não pode expor segredos"
                    );
                    let parsed: SupportInfo = serde_json::from_value(fixture.sample_output).expect(
                        "sample_output de get_support_info deve desserializar em SupportInfo",
                    );
                    assert!(!parsed.app_version.is_empty());
                    assert!(!parsed.formatted_text.is_empty());
                }
                "list_track_catalog" => {
                    let parsed: Vec<TrackInfo> = serde_json::from_value(fixture.sample_output)
                        .expect(
                        "sample_output de list_track_catalog deve desserializar em Vec<TrackInfo>",
                    );
                    assert_eq!(parsed.len(), 9);
                }
                "get_track_status" => {
                    let parsed: Vec<TrackStatusItem> = serde_json::from_value(fixture.sample_output)
                        .expect(
                            "sample_output de get_track_status deve desserializar em Vec<TrackStatusItem>",
                        );
                    assert_eq!(parsed.len(), 9);
                }
                "set_track_unlocked" => {
                    let parsed: TrackStatusItem = serde_json::from_value(fixture.sample_output)
                        .expect(
                        "sample_output de set_track_unlocked deve desserializar em TrackStatusItem",
                    );
                    assert!(parsed.unlocked);
                }
                "get_paper_plan" => {
                    let parsed: degrau_core::PaperPlan = serde_json::from_value(
                        fixture.sample_output,
                    )
                    .expect("sample_output de get_paper_plan deve desserializar em PaperPlan");
                    assert!(!parsed.tracks.is_empty());
                }
                "prepare_today_sheets" => {
                    let parsed: degrau_core::PrepareTodaySheetsResult =
                        serde_json::from_value(fixture.sample_output).expect(
                            "sample_output de prepare_today_sheets deve desserializar em PrepareTodaySheetsResult",
                        );
                    assert!(!parsed.worksheet_ids.is_empty());
                }
                "set_track_sheets_per_day" => {
                    let parsed: Option<u32> = serde_json::from_value(fixture.sample_output)
                        .expect("sample_output de set_track_sheets_per_day deve desserializar em Option<u32>");
                    assert!(parsed.is_none_or(|v| v <= degrau_core::MAX_SHEETS_PER_DAY_OVERRIDE));
                }
                other => panic!("Validação de schema ausente para comando {other}"),
            }
        }

        let mut actual_files = HashSet::new();
        for entry in std::fs::read_dir(&dir).expect("Falha ao listar fixtures") {
            let entry = entry.expect("Entrada inválida no diretório de fixtures");
            let name = entry.file_name().to_string_lossy().to_string();
            if name.ends_with(".json") {
                actual_files.insert(name);
            }
        }

        assert_eq!(
            actual_files,
            expected_files,
            "Fixtures órfãs ou ausentes detectadas em {}",
            dir.display()
        );
    }
}
