systemContext axleScribe "SystemContext" "Who uses the current scanner and what does it provide?" {
    include operator axleScribe
    autoLayout lr
}

container axleScribe "Containers" "What application does the operator run?" {
    include operator axleScribe.cli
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
