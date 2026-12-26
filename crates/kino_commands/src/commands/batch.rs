use kino_document::Is;

use super::run;
use crate::about::define;
use crate::args::Args;
use crate::envelope::Refusal;
use crate::names::Called;
use crate::shape::Commands;
use crate::work::{Done, Work};

define! {
    /// Does several commands as one step. Each sees what those before it did, and when one of
    /// them cannot be done, none is.
    Command "batch" => batch, Edit, Quick, ["여러 일을 한 번에", "Several commands as one step"],
    Batch {
        /// What the step is called.
        name: Called,
        /// The commands.
        commands: Commands,
    }
}

fn batch(work: &mut Work, args: Batch) -> Done {
    // Whoever looks at the steps reads the name there.
    let Batch {
        name: _name,
        commands,
    } = args;
    for (one, number) in commands.0.into_iter().zip(1..) {
        let done = || {
            let mut one = Args::new(one)?;
            let name: String = one.take("name")?;
            let args = one.raw("args");
            one.end()?;
            if name.starts_with("history.") {
                return Err(Refusal::bad(format!("{name} cannot be part of a batch")));
            }
            run(
                work,
                &name,
                args.unwrap_or_else(|| Is::Object(Vec::new()).into()),
            )
        };
        done().map_err(|refusal| Refusal {
            say: format!("command {number}: {}", refusal.say),
            ..refusal
        })?;
    }
    Ok(())
}
