---- MODULE FleetCredentialsHarnessRoles ----
EXTENDS TLC

VARIABLES sourceCell, sourceLoader, targetCell, request

INSTANCE FleetCredentialsHarness WITH
    BrokenCacheEviction <- FALSE,
    RolesEnabled <- TRUE
====