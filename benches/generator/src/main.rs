use clap::Parser;
use generator::cli::GeneratorArgs;
use generator::run;

fn main() -> anyhow::Result<()> {
    let args = GeneratorArgs::parse();
    let report = run(args)?;

    println!("============================================================");
    println!("  Archon Synthetic Monorepo Generator");
    println!("============================================================");
    println!("Output directory : {}", report.output_dir.display());
    println!("Target LOC       : {}", report.target_loc);
    println!("Actual LOC       : {}", report.total_loc);
    println!("Packages count   : {}", report.packages_count);
    println!("Files count      : {}", report.files_count);
    println!("Generation time  : {} ms", report.duration_ms);
    println!("------------------------------------------------------------");
    println!("Language Breakdown:");
    for (lang, loc) in &report.language_loc {
        println!("  - {:<12}: {:>7} LOC", lang, loc);
    }
    println!("------------------------------------------------------------");
    println!("Injected Violations:");
    println!("  - Domain leaks ({}):", report.domain_leaks.len());
    for leak in &report.domain_leaks {
        println!("    * {}", leak);
    }
    println!("  - Cycle traps ({} steps):", report.cycle_traps.len());
    for cycle in &report.cycle_traps {
        println!("    * {}", cycle);
    }
    println!("============================================================");

    Ok(())
}
