workspace "AxleScribe" "Architecture of the local scanner and saved-report importer." {

    !identifiers hierarchical

    configuration {
        scope softwaresystem
    }

    !docs overview
    !adrs decisions

    properties {
        "structurizr.inspection.model.softwaresystem.documentation" "ignore"
        "structurizr.inspection.model.softwaresystem.decisions" "ignore"
    }

    model {
        !include model/people-systems.dsl
        !include model/containers.dsl
    }

    views {
        !include model/views.dsl
        !include model/styles.dsl
    }
}
