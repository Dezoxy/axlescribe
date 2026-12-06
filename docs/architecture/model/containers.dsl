axleScribe = softwareSystem "AxleScribe" "Imports, inspects and compares saved Auto-Scans and simulates diagnostic scans." {
    cli = container "Diagnostic CLI" "Imports, inspects and compares saved reports and runs simulated scans in one local process." "Rust" "Layer Scan" {
        command = component "Command and report" "Parses flags, writes results to stdout or a selected export file and sets the exit status." "Rust CLI" "Layer Scan"
        importer = component "Auto-Scan importer" "Decodes a saved English report and extracts available evidence." "Rust" "Layer Scan"
        report = component "Diagnostic report" "Holds source, controller evidence and faults for rendering or JSON." "Rust and serde" "Layer Scan"
        comparison = component "Saved scan comparison" "Matches addresses and classifies differences using available evidence." "Rust" "Layer Scan"
        scan = component "Scan engine" "Discovers modules and reads identification and fault codes." "Rust" "Layer Scan"
        protocol = component "Tester protocol stack" "Encodes requests and decodes replies." "automotive, UDS over ISO-TP" "Layer Scan"
        guard = component "Frame guard" "Checks outgoing frames against the allowlist." "CanAdapter wrapper" "Layer Scan"
        bus = component "Virtual CAN bus" "Delivers frames to the peer and echoes sends to the sender." "In-process channels" "Layer Simulation"
        car = component "Simulated car" "Answers requests as the gateway and simulated modules." "Rust and automotive" "Layer Simulation"
    }
}

operator -> axleScribe.cli "Imports, inspects or compares saved Auto-Scans or starts a simulated scan" "Terminal"

axleScribe.cli.command -> axleScribe.cli.scan "Starts a scan" "Rust function call"
axleScribe.cli.scan -> axleScribe.cli.protocol "Issues targeted diagnostic requests" "Rust library API"
axleScribe.cli.protocol -> axleScribe.cli.guard "Submits outgoing tester frames" "Classic CAN"
axleScribe.cli.guard -> axleScribe.cli.bus "Forwards allowed frames" "CanAdapter"
axleScribe.cli.bus -> axleScribe.cli.car "Delivers tester frames to the simulator" "Virtual CAN"

axleScribe.cli.command -> axleScribe.cli.importer "Passes saved report bytes" "Rust function call"
axleScribe.cli.importer -> axleScribe.cli.report "Builds a versioned report" "Rust data"
axleScribe.cli.command -> axleScribe.cli.report "Formats imported, inspected or simulated evidence" "Text or JSON"

axleScribe.cli.command -> axleScribe.cli.comparison "Requests a before and after comparison" "Rust function call"
axleScribe.cli.comparison -> axleScribe.cli.report "Reads two imported reports" "Rust data"
