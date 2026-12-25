---- MODULE FleetCredentialsHarnessRoles ----
(* Role-bearing harness instantiation: w1 loads its target through the
   CredentialSpec::Role path, so RoleSucceeded, RoleFailed, and CancelRoleLoad
   are reachable and checked against Safety and EveryStartedTargetSettles. *)
EXTENDS TLC

VARIABLES sourceCell, sourceLoader, targetCell, request

INSTANCE FleetCredentialsHarness WITH
    BrokenCacheEviction <- FALSE,
    RolesEnabled <- TRUE
====