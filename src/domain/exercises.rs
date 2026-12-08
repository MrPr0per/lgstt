use super::experiment::LogInfo;
use anyhow::{Context, bail, ensure};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ExerciseDefinition {
    pub(crate) label: String,
    pub(crate) unit_label: String,
    #[serde(default)]
    aliases: Vec<String>,
    full_name: Option<String>,
}

pub(crate) struct ExerciseCatalog {
    definitions: BTreeMap<String, ExerciseDefinition>,
    keys_by_name: HashMap<String, String>,
}

impl ExerciseCatalog {
    pub(crate) fn new(overrides: BTreeMap<String, ExerciseDefinition>) -> anyhow::Result<Self> {
        let mut definitions = BTreeMap::new();
        for (key, alias, label) in [
            ("pullup", "p", "Подтягивания"),
            ("squat", "s", "Приседания"),
            ("abs", "a", "Пресс"),
            ("pushup", "u", "Отжимания"),
        ] {
            definitions.insert(
                key.to_owned(),
                ExerciseDefinition {
                    label: label.to_owned(),
                    unit_label: "р".to_owned(),
                    aliases: vec![alias.to_owned()],
                    full_name: None,
                },
            );
        }
        definitions.extend(overrides);

        let mut keys_by_name = HashMap::new();
        for (key, definition) in &definitions {
            ensure!(
                !key.trim().is_empty(),
                "Ключ упражнения не может быть пустым"
            );
            for label in [&definition.label, &definition.unit_label] {
                ensure!(
                    !label.trim().is_empty() && !label.chars().any(char::is_control),
                    "Название и единица упражнения {key:?} должны быть непустым текстом"
                );
            }
            let full_name = definition.full_name.as_deref().unwrap_or(key);
            for name in
                std::iter::once(full_name).chain(definition.aliases.iter().map(String::as_str))
            {
                ensure!(
                    !name.is_empty() && name.bytes().all(|byte| byte.is_ascii_alphabetic()),
                    "Недопустимое имя {name:?} у упражнения {key:?}: используйте латинские буквы"
                );
                let name = name.to_ascii_lowercase();
                if let Some(previous_key) = keys_by_name.insert(name.clone(), key.clone()) {
                    ensure!(
                        previous_key == *key,
                        "Имя {name:?} занято упражнениями {previous_key:?} и {key:?}"
                    );
                }
            }
        }
        Ok(Self {
            definitions,
            keys_by_name,
        })
    }

    pub(crate) fn definitions(&self) -> &BTreeMap<String, ExerciseDefinition> {
        &self.definitions
    }

    pub(crate) fn parse(&self, mut args: &str) -> anyhow::Result<Vec<ExerciseQuantity>> {
        let mut quantities = Vec::new();
        let mut seen = HashSet::new();
        while !args.trim().is_empty() {
            args = args.trim_start();
            let (name, rest) =
                args.split_at(args.bytes().take_while(u8::is_ascii_alphabetic).count());
            ensure!(!name.is_empty(), "Ожидалось имя упражнения перед {args:?}");
            let key = self
                .keys_by_name
                .get(&name.to_ascii_lowercase())
                .with_context(|| format!("Неизвестное упражнение {name:?}"))?;
            let rest = rest.trim_start();
            let (number, remainder) =
                rest.split_at(rest.bytes().take_while(u8::is_ascii_digit).count());
            let quantity: u32 = number
                .parse()
                .ok()
                .filter(|value| *value > 0)
                .with_context(|| {
                    format!(
                        "После {name:?} ожидается положительное целое число в пределах {}",
                        u32::MAX
                    )
                })?;
            if !seen.insert(key) {
                bail!(
                    "Упражнение {:?} указано дважды",
                    self.definitions[key].label
                );
            }
            quantities.push(ExerciseQuantity {
                key: key.clone(),
                quantity,
            });
            args = remainder;
        }
        ensure!(
            !quantities.is_empty(),
            "Введите упражнения, например: e p5s15"
        );
        Ok(quantities)
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub(crate) struct ExerciseQuantity {
    pub(crate) key: String,
    pub(crate) quantity: u32,
}

pub(crate) const WEEK_DAYS: usize = 7;

pub(crate) struct ExerciseWeek<'a> {
    pub(crate) today: NaiveDate,
    pub(crate) active_days: usize,
    pub(crate) rows: BTreeMap<&'a str, [u64; WEEK_DAYS]>,
}

impl<'a> ExerciseWeek<'a> {
    pub(crate) fn from_logs(today: NaiveDate, logs: &'a [LogInfo<Vec<ExerciseQuantity>>]) -> Self {
        let mut rows = BTreeMap::<&str, [u64; WEEK_DAYS]>::new();
        let mut day_active = [false; WEEK_DAYS];
        for log in logs {
            let age = (today - log.datetime.date_naive()).num_days();
            let Ok(day) = usize::try_from(age) else {
                continue;
            };
            if day >= WEEK_DAYS {
                continue;
            }
            for entry in &log.payload {
                rows.entry(&entry.key).or_default()[day] += u64::from(entry.quantity);
                day_active[day] = true;
            }
        }
        Self {
            today,
            active_days: day_active.into_iter().filter(|active| *active).count(),
            rows,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Days, Local, TimeZone};

    #[test]
    fn parses_aliases_and_rejects_duplicate_keys() -> anyhow::Result<()> {
        let catalog = ExerciseCatalog::new(serde_json::from_str(
            r#"{"plank":{"label":"Планка","unit_label":"сек","aliases":["pl","plk"]}}"#,
        )?)?;
        for input in ["pl45p5", "plk 45 p5", "plank45 P 5"] {
            let quantities = catalog.parse(input)?;
            assert_eq!((&*quantities[0].key, quantities[0].quantity), ("plank", 45));
            assert_eq!((&*quantities[1].key, quantities[1].quantity), ("pullup", 5));
        }
        assert_eq!(catalog.parse("s15p5")?[0].key, "squat");
        for input in [
            "",
            "p0",
            "p4294967296",
            "p5?",
            "p5unknown7",
            "p5s",
            "pl45plk60",
            "p5pullup3",
        ] {
            assert!(catalog.parse(input).is_err(), "accepted {input:?}");
        }
        Ok(())
    }

    #[test]
    fn reports_conflicting_names_from_the_effective_catalog() -> anyhow::Result<()> {
        let result = ExerciseCatalog::new(serde_json::from_str(
            r#"{"plank":{"label":"Планка","unit_label":"сек","aliases":["P"]}}"#,
        )?);
        let Err(error) = result else {
            panic!("conflicting alias was accepted");
        };
        let description = error.to_string();
        assert!(description.contains("\"p\""));
        assert!(description.contains("plank"));
        assert!(description.contains("pullup"));
        Ok(())
    }

    #[test]
    fn aggregates_seven_calendar_days_across_alias_changes() -> anyhow::Result<()> {
        let before = ExerciseCatalog::new(serde_json::from_str(
            r#"{"plank":{"label":"Планка","unit_label":"сек","aliases":["pl"]}}"#,
        )?)?;
        let after = ExerciseCatalog::new(serde_json::from_str(
            r#"{"plank":{"label":"Планка","unit_label":"сек","aliases":["h"],"full_name":"hold"}}"#,
        )?)?;
        assert!(after.parse("pl45").is_err());
        let today = NaiveDate::from_ymd_opt(2026, 1, 3).unwrap();
        let log = |date: NaiveDate, payload| LogInfo {
            datetime: Local
                .from_local_datetime(&date.and_hms_opt(12, 0, 0).unwrap())
                .single()
                .unwrap(),
            payload,
        };
        let logs = [
            log(today, before.parse("pl45p5")?),
            log(today, after.parse("h60")?),
            log(today - Days::new(6), after.parse("hold30")?),
            log(today - Days::new(7), after.parse("h90")?),
            log(today + Days::new(1), after.parse("h90")?),
        ];
        let week = ExerciseWeek::from_logs(today, &logs);
        assert_eq!(week.rows["plank"], [105, 0, 0, 0, 0, 0, 30]);
        assert_eq!(week.rows["pullup"], [5, 0, 0, 0, 0, 0, 0]);
        assert_eq!(week.active_days, 2);
        Ok(())
    }
}
