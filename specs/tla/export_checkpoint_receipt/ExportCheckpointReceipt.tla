---- MODULE ExportCheckpointReceipt ----
EXTENDS Naturals
CONSTANT Policy
VARIABLES phase, cp, synced, flushed, temp, receipt, failed, resume, tail
vars == <<phase, cp, synced, flushed, temp, receipt, failed, resume, tail>>
Init == /\ phase = "DataStaged" /\ cp = 1 /\ synced = 1
        /\ flushed = FALSE /\ temp = FALSE /\ receipt = FALSE /\ failed = FALSE
        /\ resume = 0 /\ tail = 2
SyncData == /\ phase = "DataStaged" /\ phase' = "Temp" /\ synced' = 2
            /\ temp' = TRUE /\ UNCHANGED <<cp,flushed,receipt,failed,resume,tail>>
SkipData == /\ Policy = "SkipData" /\ phase = "DataStaged" /\ phase' = "Temp"
            /\ temp' = TRUE /\ UNCHANGED <<cp,synced,flushed,receipt,failed,resume,tail>>
Flush == /\ phase = "Temp" /\ phase' = "Flushed" /\ flushed' = TRUE
         /\ UNCHANGED <<cp,synced,temp,receipt,failed,resume,tail>>
SyncTemp == /\ phase = "Flushed" /\ phase' = "Synced"
            /\ UNCHANGED <<cp,synced,flushed,temp,receipt,failed,resume,tail>>
SkipFlush == /\ Policy = "SkipFlush" /\ phase = "Temp" /\ phase' = "Synced"
            /\ UNCHANGED <<cp,synced,flushed,temp,receipt,failed,resume,tail>>
Rename == /\ phase = "Synced" /\ phase' = "Renamed" /\ cp' = 2 /\ temp' = FALSE
          /\ UNCHANGED <<synced,flushed,receipt,failed,resume,tail>>
SyncDir == /\ phase = "Renamed" /\ phase' = "DirSynced"
           /\ UNCHANGED <<cp,synced,flushed,temp,receipt,failed,resume,tail>>
Success == /\ (phase = "DirSynced" \/ (Policy = "EarlySuccess" /\ phase = "Renamed"))
           /\ receipt' = TRUE /\ UNCHANGED <<phase,cp,synced,flushed,temp,failed,resume,tail>>
Fail == /\ phase \in {"DataStaged", "Temp", "Flushed", "Synced", "Renamed"} /\ ~receipt
        /\ phase' = "Failed" /\ failed' = TRUE /\ temp' = FALSE
        /\ UNCHANGED <<cp,synced,flushed,receipt,resume,tail>>
Restart == /\ phase = "Failed" /\ phase' = "Restarted" /\ resume' = cp /\ tail' = cp
           /\ UNCHANGED <<cp,synced,flushed,temp,receipt,failed>>
Next == SyncData \/ SkipData \/ Flush \/ SyncTemp \/ SkipFlush \/ Rename \/ SyncDir \/ Success \/ Fail \/ Restart
Spec == Init /\ [][Next]_vars
TypeOK == /\ phase \in {"DataStaged","Temp","Flushed","Synced","Renamed","DirSynced","Failed","Restarted"}
          /\ cp \in 1..2 /\ synced \in 1..2 /\ resume \in 0..2 /\ tail \in 1..2
          /\ <<flushed,temp,receipt,failed>> \in BOOLEAN \X BOOLEAN \X BOOLEAN \X BOOLEAN
AdvertisedDataSynced == cp <= synced
AdvertisedTempFlushed == cp = 2 => flushed
SuccessRequiresDirSync == receipt => phase = "DirSynced"
RestartReadsNamedCheckpointOnly == resume # 0 => resume = cp /\ tail = cp /\ ~temp
NoFailedNewResume == ~(failed /\ resume = 2)
NoFailedOldResume == ~(failed /\ resume = 1 /\ tail = 1)
NoSuccess == ~receipt
====
