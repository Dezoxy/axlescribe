systemContext axleScribe "SystemContext" "Who uses the current scanner and what does it provide?" {
    include operator axleScribe hexV2
    autoLayout lr
}

container axleScribe "Containers" "What application does the operator run?" {
    include operator axleScribe.cli hexV2
    autoLayout lr
}

component axleScribe.cli "UsbProbeComponents" "How does the macOS CLI read the USB descriptor?" {
    include axleScribe.cli.command axleScribe.cli.usbProbe hexV2
    autoLayout lr
}

component axleScribe.cli "ScanComponents" "How does a diagnostic request reach a simulated module?" {
    include axleScribe.cli.command axleScribe.cli.scan axleScribe.cli.protocol
    include axleScribe.cli.guard axleScribe.cli.bus axleScribe.cli.car
    autoLayout tb 120 90
}

component axleScribe.cli "ImportComponents" "How does the CLI process saved diagnostic files?" {
    include axleScribe.cli.command axleScribe.cli.importer axleScribe.cli.report axleScribe.cli.comparison
    include axleScribe.cli.blockMap axleScribe.cli.measurementLog axleScribe.cli.csvRecords
    include axleScribe.cli.measurementRecorder axleScribe.cli.opticalReport
    include axleScribe.cli.profile
    autoLayout lr
}

component axleScribe.cli "ClearComponents" "How do simulated clearing and run inspection use local evidence?" {
    include axleScribe.cli.command axleScribe.cli.clearing axleScribe.cli.clearRun
    include axleScribe.cli.scan axleScribe.cli.protocol axleScribe.cli.guard
    include axleScribe.cli.bus axleScribe.cli.car
    autoLayout tb 120 90
}
