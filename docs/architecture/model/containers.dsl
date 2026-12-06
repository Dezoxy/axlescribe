axleScribe = softwareSystem "AxleScribe" "Works with saved VCDS reports, logs and profiles and simulates diagnostic scans and records a synthetic measurement session." {
    cli = container "Diagnostic CLI" "Works with saved diagnostic files and runs simulated scans in one local process." "Rust" "Layer Scan" {
        command = component "Command and report" "Parses flags, writes results to stdout or a selected export file and sets the exit status." "Rust CLI" "Layer Scan"
        importer = component "Auto-Scan importer" "Decodes a saved English report and extracts available evidence." "Rust" "Layer Scan"
        opticalReport = component "Optical bus report parser" "Reads a saved Standard diagnostic table and preserves printed controller labels and electrical and optical outcomes." "Rust and serde" "Layer Scan"
        blockMap = component "Measuring-block map parser and comparison" "Parses classic VCDS CSV, preserves metadata and ordered field observations, and compares saved maps by printed group identifier." "Rust and serde" "Layer Scan"
        measurementLog = component "Measurement log parser and replay" "Reads saved named and legacy VCDS logs and orders readings by timestamp within each recording section." "Rust and serde" "Layer Scan"
        measurementRecorder = component "Synthetic measurement recorder" "Serializes synthetic observations and virtual timestamps in the replay CSV format." "Rust and csv" "Layer Simulation"
        profile = component "Chassis profile inspection" "Shows matching profile rows and literal entry tokens from a caller-selected local file." "Rust and serde" "Layer Scan"
        csvRecords = component "CSV record reader" "Decodes CSV records and checks quoting while tracking physical line numbers." "Rust and csv" "Layer Scan"
        report = component "Diagnostic report" "Holds source, controller evidence and faults for rendering or JSON." "Rust and serde" "Layer Scan"
        comparison = component "Saved scan comparison" "Matches addresses and classifies differences using available evidence." "Rust" "Layer Scan"
        scan = component "Scan engine" "Discovers modules and reads identification and fault codes." "Rust" "Layer Scan"
        protocol = component "Tester protocol stack" "Encodes requests and decodes replies." "automotive, UDS over ISO-TP" "Layer Scan"
        guard = component "Frame guard" "Checks outgoing frames against the allowlist." "CanAdapter wrapper" "Layer Scan"
        bus = component "Virtual CAN bus" "Delivers frames to the peer and echoes sends to the sender." "In-process channels" "Layer Simulation"
        car = component "Simulated car" "Answers requests as the gateway and simulated modules." "Rust and automotive" "Layer Simulation"
    }
}

operator -> axleScribe.cli "Works with saved VCDS files or starts a simulated scan" "Terminal"

axleScribe.cli.command -> axleScribe.cli.scan "Starts a scan" "Rust function call"
axleScribe.cli.scan -> axleScribe.cli.protocol "Issues targeted diagnostic requests" "Rust library API"
axleScribe.cli.protocol -> axleScribe.cli.guard "Submits outgoing tester frames" "Classic CAN"
axleScribe.cli.guard -> axleScribe.cli.bus "Forwards allowed frames" "CanAdapter"
axleScribe.cli.bus -> axleScribe.cli.car "Delivers tester frames to the simulator" "Virtual CAN"

axleScribe.cli.command -> axleScribe.cli.importer "Passes saved report bytes" "Rust function call"
axleScribe.cli.command -> axleScribe.cli.opticalReport "Parses a saved Standard table for local output" "Rust function call, text or JSON"
axleScribe.cli.command -> axleScribe.cli.blockMap "Parses saved map bytes and formats the result" "Rust function call, text or JSON"
axleScribe.cli.command -> axleScribe.cli.measurementLog "Parses and orders saved measurement readings for output" "Rust function call, text or JSON"
axleScribe.cli.command -> axleScribe.cli.measurementRecorder "Provides a staging writer for a new local CSV" "Rust function call"
axleScribe.cli.command -> axleScribe.cli.profile "Selects profile rows by chassis code" "Rust function call, text or JSON"
axleScribe.cli.blockMap -> axleScribe.cli.csvRecords "Reads map records" "Rust function call"
axleScribe.cli.measurementLog -> axleScribe.cli.csvRecords "Reads recording headers and sample records" "Rust function call"
axleScribe.cli.importer -> axleScribe.cli.report "Builds a versioned report" "Rust data"
axleScribe.cli.command -> axleScribe.cli.report "Formats imported, inspected or simulated evidence" "Text or JSON"

axleScribe.cli.command -> axleScribe.cli.comparison "Requests a before and after comparison" "Rust function call"
axleScribe.cli.comparison -> axleScribe.cli.report "Reads two imported reports" "Rust data"
