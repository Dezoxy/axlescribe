carScan = softwareSystem "car-scan" "Reads identification and fault codes from a simulated car." {
    cli = container "Diagnostic CLI" "Runs the scanner and the simulated car in one process." "Rust" "Layer Scan" {
        command = component "Command and report" "Parses flags, prints the report and sets the exit status." "Rust CLI" "Layer Scan"
        scan = component "Scan engine" "Discovers modules and reads identification and fault codes." "Rust" "Layer Scan"
        protocol = component "Tester protocol stack" "Encodes requests and decodes replies." "automotive, UDS over ISO-TP" "Layer Scan"
        guard = component "Frame guard" "Checks outgoing frames against the allowlist." "CanAdapter wrapper" "Layer Scan"
        bus = component "Virtual CAN bus" "Delivers frames to the peer and echoes sends to the sender." "In-process channels" "Layer Simulation"
        car = component "Simulated car" "Answers requests as the gateway and simulated modules." "Rust and automotive" "Layer Simulation"
    }
}

operator -> carScan.cli "Starts a simulated scan and reads the report" "Terminal"

carScan.cli.command -> carScan.cli.scan "Starts a scan" "Rust function call"
carScan.cli.scan -> carScan.cli.protocol "Issues targeted diagnostic requests" "Rust library API"
carScan.cli.protocol -> carScan.cli.guard "Submits outgoing tester frames" "Classic CAN"
carScan.cli.guard -> carScan.cli.bus "Forwards allowed frames" "CanAdapter"
carScan.cli.bus -> carScan.cli.car "Delivers tester frames to the simulator" "Virtual CAN"
