use crate::domain::exercises::{ExerciseCatalog, ExerciseQuantity, ExerciseWeek, WEEK_DAYS};
use chrono::Days;
use std::io::{self, Write};

pub(crate) fn write_confirmation(
    output: &mut impl Write,
    catalog: &ExerciseCatalog,
    quantities: &[ExerciseQuantity],
) -> io::Result<()> {
    write!(output, "Записано ")?;
    for (index, entry) in quantities.iter().enumerate() {
        if index > 0 {
            write!(output, ", ")?;
        }
        let definition = &catalog.definitions()[&entry.key];
        write!(
            output,
            "{} +{} {}",
            definition.label, entry.quantity, definition.unit_label
        )?;
    }
    writeln!(output)
}

pub(crate) fn write_week(
    output: &mut impl Write,
    catalog: &ExerciseCatalog,
    week: &ExerciseWeek<'_>,
    width: usize,
    color: bool,
) -> io::Result<()> {
    let dates: [_; WEEK_DAYS] = std::array::from_fn(|day| {
        (week.today - Days::new(day as u64))
            .format("%d.%m")
            .to_string()
    });
    let rows: Vec<_> = catalog
        .definitions()
        .iter()
        .map(|(key, definition)| {
            let values = week.rows.get(key.as_str()).copied().unwrap_or_default();
            (
                format!("{} ({})", definition.label, definition.unit_label),
                values,
            )
        })
        .collect();
    let cell_width = rows
        .iter()
        .flat_map(|(_, values)| values)
        .map(|value| value.to_string().len())
        .max()
        .unwrap_or(0)
        .max(5);
    let label_width = rows
        .iter()
        .map(|(label, _)| label.chars().count())
        .max()
        .unwrap_or(0);
    let labels_on_own_line = label_width + cell_width + 1 > width;
    let table_label_width = if labels_on_own_line { 0 } else { label_width };
    let days_per_block = (width.saturating_sub(table_label_width) / (cell_width + 1)).max(1);

    for start in (0..WEEK_DAYS).step_by(days_per_block) {
        let end = (start + days_per_block).min(WEEK_DAYS);
        writeln!(output)?;
        write!(output, "{:table_label_width$}", "")?;
        for date in &dates[start..end] {
            write!(output, " {date:>cell_width$}")?;
        }
        writeln!(output)?;
        for (label, values) in &rows {
            let maximum = values.iter().copied().max().unwrap_or(0);
            if labels_on_own_line {
                writeln!(output, "{label}")?;
            } else {
                write!(output, "{label:table_label_width$}")?;
            }
            for &value in &values[start..end] {
                write!(output, " ")?;
                write_value(output, value, maximum, cell_width, color)?;
            }
            writeln!(output)?;
        }
    }

    writeln!(
        output,
        "\nАктивных дней {} из {WEEK_DAYS}",
        week.active_days
    )?;
    for (key, definition) in catalog.definitions() {
        let total: u64 = week
            .rows
            .get(key.as_str())
            .iter()
            .flat_map(|days| days.iter())
            .sum();
        if total > 0 {
            writeln!(
                output,
                "{} за неделю {} {}",
                definition.label, total, definition.unit_label
            )?;
        }
    }
    Ok(())
}

fn write_value(
    output: &mut impl Write,
    value: u64,
    maximum: u64,
    width: usize,
    color: bool,
) -> io::Result<()> {
    if value == 0 {
        return write!(output, "{:>width$}", "-");
    }
    if !color {
        return write!(output, "{value:>width$}");
    }
    let ratio = value as f64 / maximum as f64;
    let green = (30.0 + 78.0 * ratio).round() as u8;
    let blue = (38.0 + 94.0 * ratio).round() as u8;
    write!(
        output,
        "\x1b[48;2;20;{green};{blue}m\x1b[38;2;255;255;255m{value:>width$}\x1b[0m"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;
    use std::collections::BTreeMap;

    #[test]
    fn draws_every_day_in_narrow_output_and_colors_relative_to_each_row() -> anyhow::Result<()> {
        let catalog = ExerciseCatalog::new(Default::default())?;
        let week = ExerciseWeek {
            today: NaiveDate::from_ymd_opt(2026, 12, 9).unwrap(),
            active_days: 2,
            rows: BTreeMap::from([
                ("pullup", [5, 0, 10, 0, 0, 0, 0]),
                ("squat", [15, 0, 30, 0, 0, 0, 0]),
            ]),
        };
        let mut plain = Vec::new();
        write_week(&mut plain, &catalog, &week, 35, false)?;
        let plain = String::from_utf8(plain)?;
        assert!(!plain.contains('\x1b'));
        for day in 3..=9 {
            assert_eq!(plain.matches(&format!("0{day}.12")).count(), 1);
        }
        assert!(plain.lines().all(|line| line.chars().count() <= 35));
        assert!(plain.contains("Подтягивания (р)"));
        assert!(plain.contains("Активных дней 2 из 7"));
        assert!(plain.contains("Приседания за неделю 45 р"));

        let mut colored = Vec::new();
        write_week(&mut colored, &catalog, &week, 80, true)?;
        let colored = String::from_utf8(colored)?;
        assert_eq!(colored.matches("\x1b[48;2;20;69;85m").count(), 2);
        assert_eq!(colored.matches("\x1b[48;2;20;108;132m").count(), 2);
        assert!(colored.contains("     -"));
        Ok(())
    }
}
