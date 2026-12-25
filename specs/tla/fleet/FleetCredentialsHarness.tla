---- MODULE FleetCredentialsHarness ----
(* Concrete instantiation of FleetCredentials for TLC. The model's constants
   take function/state-tag values, which TLC's .cfg grammar cannot express,
   so the mapping is fixed here (the standard INSTANCE WITH pattern). The
   mutation and role switches stay configurable so the witness and role cfgs
   remain one-line. *)
EXTENDS TLC

CONSTANT BrokenCacheEviction, RolesEnabled

VARIABLES sourceCell, sourceLoader, targetCell, request

INSTANCE FleetCredentials WITH
    Workers <- {"w1", "w2"},
    CredentialKeys <- {"k1", "k2"},
    TargetKey <- [w \in {"w1", "w2"} |-> IF w = "w1" THEN "k1" ELSE "k2"],
    Roles <- IF RolesEnabled THEN {"w1"} ELSE {},
    NoOwner <- "noOwner",
    NoCell <- "noCell",
    EmptyCell <- "emptyCell",
    LoadingCell <- "loadingCell",
    ReadyCell <- "readyCell",
    TargetEmpty <- "targetEmpty",
    TargetLoading <- "targetLoading",
    TargetReady <- "targetReady",
    NotStarted <- "notStarted",
    Waiting <- "waiting",
    Initializing <- "initializing",
    LoadingRole <- "loadingRole",
    Ready <- "ready",
    Failed <- "failed",
    Cancelled <- "cancelled",
    MaximumEntries <- 1,
    BrokenCacheEviction <- BrokenCacheEviction
====
