use crate::domain::experiment::ExperimentsRunner;
use anyhow::Context;
use std::io::{BufRead, Stdin};

pub(crate) struct Cli {
    pub(crate) stdin: Stdin,
    pub(crate) experiments_runner: Box<dyn ExperimentsRunner>,
}

impl Cli {
    pub(crate) fn run_mainloop(&self) -> anyhow::Result<()> {
        println!("Enter events (w 65, e p5s15):");
        self.run_lines(self.stdin.lock())
    }

    fn run_lines(&self, input: impl BufRead) -> anyhow::Result<()> {
        for line in input.lines() {
            let line = line.context("failed to read line from stdin")?;
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            let (first_word, remainder) =
                line.split_once(char::is_whitespace).unwrap_or((line, ""));
            if let Err(error) = self.experiments_runner.run(first_word, remainder) {
                eprintln!("{error:#}");
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::ExercisesExperiment;
    use crate::domain::exercises::{ExerciseCatalog, ExerciseQuantity};
    use crate::domain::experiment::{Experiment, RepoOfLogs};
    use crate::infrastructure::{DefaultExperimentsRunner, FileRepoOfLogs};
    use std::{cell::Cell, rc::Rc};

    struct WeightProbe(Rc<Cell<u32>>);

    impl Experiment for WeightProbe {
        fn name(&self) -> &'static str {
            "weight"
        }

        fn run(&self, input: &str) -> anyhow::Result<()> {
            assert_eq!(input, "65");
            self.0.set(self.0.get() + 1);
            Ok(())
        }
    }

    #[test]
    fn routes_exercises_and_continues_after_rejected_entries() -> anyhow::Result<()> {
        let directory = std::env::temp_dir().join(format!("lgstt-cli-{}", rand::random::<u64>()));
        std::fs::create_dir(&directory)?;
        let repo = || FileRepoOfLogs::new(&directory, "exercises");
        let mut runner = DefaultExperimentsRunner::new();
        let weight_calls = Rc::new(Cell::new(0));
        runner.register_experiments(vec![
            Box::new(ExercisesExperiment {
                catalog: ExerciseCatalog::new(Default::default())?,
                repo: Box::new(repo()),
            }),
            Box::new(WeightProbe(Rc::clone(&weight_calls))),
        ]);
        let cli = Cli {
            stdin: std::io::stdin(),
            experiments_runner: Box::new(runner),
        };

        let run =
            cli.run_lines(&b"e p5s15\ne p5pullup3\ne p5s0\nexercises u12 a 20 p3\nw 65\n"[..]);
        let logs = RepoOfLogs::<Vec<ExerciseQuantity>>::load(&repo());
        let _ = std::fs::remove_file(directory.join("exercises.jsonl"));
        std::fs::remove_dir(&directory)?;
        run?;
        let logs = logs?;
        assert_eq!(logs.len(), 2);
        assert_eq!(logs[0].payload.len(), 2);
        assert_eq!(logs[0].payload[1].quantity, 15);
        assert_eq!(logs[1].payload.len(), 3);
        assert_eq!(logs[1].payload[2].quantity, 3);
        assert_eq!(weight_calls.get(), 1);
        Ok(())
    }
}
