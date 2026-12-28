---- MODULE FleetCredentialsHarnessEvictLoading ----
EXTENDS TLC

VARIABLES sourceCell, sourceLoader, targetCell, request

INSTANCE FleetCredentialsHarness WITH
    BrokenCacheEviction <- TRUE,
    RolesEnabled <- FALSE
====