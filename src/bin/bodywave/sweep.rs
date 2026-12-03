//! `bodywave sweep`: one subevent inversion per structure on the same
//! records.

use std::fs;
use std::path::Path;

use bodywave::event::Files;
use bodywave::structures::Model;
use bodywave::sweep::{self, Row};

use crate::files::{config, named_structure, write};
use crate::records::records;
use crate::run::{compute, figures, solve};
use crate::ui::{self, Failure, Spinner, Steps};

pub fn sweep(path: &Path, structures: &[String]) -> Result<(), Failure> {
    let config = config(path)?;
    let beside = Files::beside(path);
    let built_in: Vec<String>;
    let structures = if structures.is_empty() {
        built_in = Model::ALL.map(|m| m.name().to_owned()).to_vec();
        &built_in
    } else {
        structures
    };
    // Every structure is checked before the fetch, which takes minutes.
    let models = structures
        .iter()
        .map(|arg| named_structure(&config, arg))
        .collect::<Result<Vec<_>, _>>()?;
    let waveforms = records(&config, &beside, &mut Steps::start())?;
    if let Some(c) = &config.catalogue {
        println!("{}", sweep::catalogue(c));
    }
    println!("{}", Row::header());
    let mut rows = Vec::new();
    for (name, model) in &models {
        let files = beside.under(&beside.fort1.with_file_name(name));
        fs::create_dir_all(files.fort3.parent().expect("a directory"))
            .map_err(|e| format!("{}: {e}", files.fort3.display()))?;
        let solution = {
            let _spinner = Spinner::start("Computing and inverting");
            let greens = compute(&config, model, &waveforms, &files)?;
            let solution = solve(&config, &waveforms, &greens, &files)?;
            figures(&(&solution).into(), &files)?;
            solution
        };
        let row = Row::new(name, &solution, config.catalogue.as_ref());
        println!("{}", row.line());
        rows.push(row);
    }
    let table = beside.fort1.with_file_name("sweep.csv");
    write(&table, Row::csv(&rows).as_bytes())?;
    ui::notice(format_args!("{} written", table.display()));
    Ok(())
}
