use crate::domain::exercises::{ExerciseCatalog, ExerciseQuantity, ExerciseWeek};
use crate::domain::experiment::{Experiment, RepoOfLogs};
use crate::presentation::exercise_table::{write_confirmation, write_week};
use anyhow::Context;
use chrono::Local;
use std::io::{self, IsTerminal, Write};
use terminal_size::{Width, terminal_size_of};

pub(crate) struct ExercisesExperiment {
    pub(crate) catalog: ExerciseCatalog,
    pub(crate) repo: Box<dyn RepoOfLogs<Vec<ExerciseQuantity>>>,
}

impl Experiment for ExercisesExperiment {
    fn name(&self) -> &'static str {
        "exercises"
    }

    fn run(&self, args: &str) -> anyhow::Result<()> {
        let quantities = self.catalog.parse(args)?;
        self.repo
            .save_to_the_end(quantities.clone())
            .context("Не удалось записать упражнения")?;

        self.show_saved(&quantities)
            .context("Упражнения уже сохранены, но вывод не завершён")
    }
}

impl ExercisesExperiment {
    fn show_saved(&self, quantities: &[ExerciseQuantity]) -> anyhow::Result<()> {
        let stdout = io::stdout();
        let color = stdout.is_terminal();
        let width = terminal_size_of(&stdout).map_or(80, |(Width(width), _)| usize::from(width));
        let mut output = stdout.lock();
        write_confirmation(&mut output, &self.catalog, quantities)?;
        output.flush()?;

        let logs = self
            .repo
            .load()
            .context("Не удалось прочитать журнал упражнений")?;
        let week = ExerciseWeek::from_logs(Local::now().date_naive(), &logs);
        write_week(&mut output, &self.catalog, &week, width, color)?;
        output.flush()?;
        Ok(())
    }
}
