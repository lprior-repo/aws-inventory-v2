---- MODULE FleetCredentialsHarnessEvictLoading ----
(* Standalone cache-eviction witness module: instantiates the harness with the
   mutation on and roles off, so a Ready target can outlive its evicted source
   cell and FleetCredentials.Safety fails. The dotted witness cfg resolves to
   FleetCredentialsHarness.tla directly; this module stays for dedicated cfgs. *)
EXTENDS TLC

VARIABLES sourceCell, sourceLoader, targetCell, request

INSTANCE FleetCredentialsHarness WITH
    BrokenCacheEviction <- TRUE,
    RolesEnabled <- FALSE
====