systemContext carScan "SystemContext" "Who uses the current scanner and what does it provide?" {
    include operator carScan
    autoLayout lr
}

container carScan "Containers" "What application does the operator run?" {
    include operator carScan.cli
    autoLayout lr
}

component carScan.cli "ScanComponents" "How does a diagnostic request reach a simulated module?" {
    include carScan.cli.command carScan.cli.scan carScan.cli.protocol
    include carScan.cli.guard carScan.cli.bus carScan.cli.car
    autoLayout tb 120 90
}
