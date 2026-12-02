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
    use degrau_core::{AppStatus, Setting};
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
