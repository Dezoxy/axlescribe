//! A deterministic synthetic measurement session in the replay CSV format.

use std::io::Write;

const OBSERVATIONS: [(u16, Option<u16>); 4] = [
    (800, Some(72)),
    (950, Some(73)),
    (1100, None),
    (850, Some(75)),
];

pub fn record(output: impl Write) -> Result<(), csv::Error> {
    let mut csv = csv::Writer::from_writer(output);
    csv.write_record(["Marker", "TIME", "Loc. SIM-RPM", "TIME", "Loc. SIM-COOLANT"])?;
    csv.write_record([
        "",
        "STAMP",
        "SIM Engine Speed",
        "STAMP",
        "SIM Coolant Temperature",
    ])?;
    csv.write_record(["", "", "/min", "", "°C"])?;

    for (second, (rpm, coolant)) in OBSERVATIONS.into_iter().enumerate() {
        csv.write_record([
            String::new(),
            format!("{second}.0"),
            rpm.to_string(),
            format!("{second}.5"),
            coolant.map(|value| value.to_string()).unwrap_or_default(),
        ])?;
    }

    csv.flush()?;
    Ok(())
}
