use benchmark_task_core::{Action, FormState};
use std::io::{self, BufRead, Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut state = FormState::default();
    let stdout = io::stdout();
    let mut output = stdout.lock();
    for line in io::stdin().lock().lines() {
        let record = serde_json::from_str(&line?)?;
        state.apply(Action::from_record(&record)?)?;
        serde_json::to_writer(&mut output, &state.snapshot())?;
        writeln!(output)?;
    }
    output.flush()?;
    Ok(())
}
