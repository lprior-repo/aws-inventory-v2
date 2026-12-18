---- MODULE AssessmentAio05 ----
EXTENDS AssessmentAio05Grammar

GregorianCalendarGrammar ==
    /\ DateOk(D20000229)
    /\ DateOk(D20240229)
    /\ ~DateOk(D20310229)
    /\ ~DateOk(D20310230)
    /\ ~DateOk(D21000229)
    /\ IsStamp("20000229")
    /\ IsStamp("20240208") /\ IsCanonical("20240208")
    /\ ~IsStamp("2026081") /\ IsCanonical("2026081")
    /\ ~IsStamp("202612020") /\ IsCanonical("202612020")
    /\ IsStamp("20240229")
    /\ ~IsStamp("20260229")
    /\ ~IsStamp("20260230")
    /\ ~IsStamp("21000229")

NoRow == Row("none", <<"none">>, "none", NoDate, SrcEmpty)
NoFixture == Fixture(NoRow, "none")

HappyRow == Row("postgres", <<"17">>, "StandardSupportEnd", D20300228, SrcSmall)
HappyReplayRow == Row("postgres", <<"17">>, "StandardSupportEnd", D20310405, SrcPostgresHappyReplay)
AuroraPostgresMajorRow ==
    Row("aurora-postgresql", <<"13">>, "StandardSupportEnd", D20260228, SrcSmall)
AuroraPostgresDottedRow ==
    Row("aurora-postgresql", <<"17", "2">>, "StandardSupportEnd", D20300228, SrcSmall)
PostgresDottedRow ==
    Row("postgres", <<"17", "2", "0">>, "StandardSupportEnd", D20300228, SrcSmall)
PostgresAmbiguityFirstRow ==
    Row("postgres", <<"17", "1">>, "StandardSupportEnd", D20310405, SrcPostgresAmbiguity)
PostgresAmbiguityRecoveryRow ==
    Row("postgres", <<"17", "2">>, "ExtendedSupportEnd", D20311005, SrcPostgresAmbiguity)
MysqlMajorRow == Row("mysql", <<"8", "4">>, "StandardSupportEnd", D20310405, SrcSmall)
MysqlPatchRow ==
    Row("mysql", <<"8", "4", "0">>, "StandardSupportEnd", D20310405, SrcSmall)
MysqlRds20260624Row ==
    Row("mysql", <<"8", "0", "46-RDS", "20260624">>, "ExtendedSupportEnd",
        D20270731, SrcSmall)
MysqlRds20261202Row ==
    Row("mysql", <<"8", "0", "46-RDS", "20261202">>, "ExtendedSupportEnd",
        D20271231, SrcSmall)
AuroraMysqlMinorRow ==
    Row("aurora-mysql", <<"3", "04">>, "StandardSupportEnd", D20261031, SrcSmall)
AuroraMysqlBarePatchRow ==
    Row("aurora-mysql", <<"3", "04", "0">>, "StandardSupportEnd", D20310405, SrcSmall)
AuroraMysql211BareRow ==
    Row("aurora-mysql", <<"2", "11", "3">>, "StandardSupportEnd", D20310405, SrcSmall)
AuroraMysql211PrefixedRow ==
    Row("aurora-mysql", <<"5", "7", "mysql_aurora", "2", "11", "3">>,
        "StandardSupportEnd", D20310405, SrcSmall)
AuroraMysql212BareHotfixRow == Row("aurora-mysql", <<"2", "12", "0", "1">>,
    "StandardSupportEnd", D20310405, SrcSmall)
AuroraMysql212PrefixedHotfixRow ==
    Row("aurora-mysql", <<"5", "7", "mysql_aurora", "2", "12", "0", "1">>,
        "StandardSupportEnd", D20310405, SrcSmall)
AuroraMysql211BareRecoveryRow ==
    Row("aurora-mysql", <<"2", "11", "4">>, "ExtendedSupportEnd", D20311005, SrcSmall)
AuroraMysql211PrefixedRecoveryRow ==
    Row("aurora-mysql", <<"5", "7", "mysql_aurora", "2", "11", "4">>,
        "ExtendedSupportEnd", D20311005, SrcSmall)
AuroraMysql211BareExtraPartFixture ==
    Fixture(Row("aurora-mysql", <<"2", "11", "3", "2">>, "StandardSupportEnd", D20310405, SrcSmall),
        "InvalidEngineVersion")
AuroraMysql211PrefixedExtraPartFixture ==
    Fixture(Row("aurora-mysql", <<"5", "7", "mysql_aurora", "2", "11", "3", "2">>,
        "StandardSupportEnd", D20310405, SrcSmall), "InvalidEngineVersion")
AuroraMysql212BareHotfixNeighborFixture ==
    Fixture([AuroraMysql212BareHotfixRow EXCEPT !.parts[4] = "2"], "InvalidEngineVersion")
AuroraMysql212PrefixedHotfixNeighborFixture ==
    Fixture([AuroraMysql212PrefixedHotfixRow EXCEPT !.parts[7] = "2"], "InvalidEngineVersion")
AuroraMysql212BareRecoveryRow ==
    Row("aurora-mysql", <<"2", "12", "4">>, "ExtendedSupportEnd", D20311005, SrcSmall)
AuroraMysql212PrefixedRecoveryRow ==
    Row("aurora-mysql", <<"5", "7", "mysql_aurora", "2", "12", "4">>,
        "ExtendedSupportEnd", D20311005, SrcSmall)
LegacyAuroraRow == Row("aurora", LegacyAuroraParts, "ExtendedSupportEnd", D20311005, SrcSmall)
LegacyAuroraConsumerRow == Row("aurora", LegacyAuroraParts, "StandardSupportEnd", D20310405,
    AsciiSource("rds:aurora:5.6.10a:standard"))
LegacyAuroraCaseFixture == Fixture(Row("aurora", <<"5", "6", "10A">>, "ExtendedSupportEnd", D20311005,
    AsciiSource("rds:aurora:5.6.10A:extended")), "InvalidEngineVersion")
LegacyAuroraRecoveryRow == Row("aurora", <<"5", "6", "10">>, "ExtendedSupportEnd", D20311005,
    AsciiSource("rds:aurora:5.6.10:extended"))
AuroraMysqlLegacyRow ==
    Row("aurora-mysql", <<"8", "0", "mysql_aurora", "3", "04", "0">>,
        "StandardSupportEnd", D20310405, SrcSmall)
AuroraMysqlPrefixedHotfixRow ==
    Row("aurora-mysql", <<"8", "0", "mysql_aurora", "3", "05", "0", "1">>,
        "ExtendedSupportEnd", D20311005, SrcAuroraMysqlHotfix)
AuroraMysqlBareHotfixRow == [AuroraMysqlPrefixedHotfixRow EXCEPT !.parts = AuroraMysqlHotfixParts]
AuroraMysql84BareHotfixRow == [AuroraMysql84Row EXCEPT !.parts = <<"8", "4", "7", "1">>,
    !.source = SrcSmall]
AuroraMysql84BareHotfixTwoRow == [AuroraMysql84Row EXCEPT !.parts = <<"8", "4", "7", "2">>,
    !.source = SrcAuroraMysql84BareHotfix]
AuroraMysql84BareHotfixNeighborFixture ==
    Fixture([AuroraMysql84BareHotfixTwoRow EXCEPT !.parts[4] = "02"], "InvalidEngineVersion")
AuroraMysql84RecoveryRow ==
    Row("aurora-mysql", <<"8", "4", "mysql_aurora", "8", "4", "8">>,
        "ExtendedSupportEnd", D20311005, SrcAuroraMysql84Recovery)
MysqlR5Row ==
    Row("mysql", <<"8", "4", "13", "R5">>, "StandardSupportEnd", D20310405, SrcSmall)
MysqlPatchR2Row == [MysqlR5Row EXCEPT !.parts[4] = "R2"]
MysqlRdsR2Row ==
    Row("mysql", <<"5", "7", "44-RDS", "20240208", "R2">>, "ExtendedSupportEnd",
        D20311005, SrcSmall)
AuroraPostgresLimitlessRow ==
    Row("aurora-postgresql", <<"16", "11-limitless">>, "StandardSupportEnd", D20260228, SrcSmall)
MariadbTrackRow ==
    Row("mariadb", <<"10", "6">>, "StandardSupportEnd", D20261231, SrcSmall)
MariadbPatchRow ==
    Row("mariadb", <<"10", "6", "28">>, "StandardSupportEnd", D20261231, SrcSmall)
FallbackRow == Row("testdb", <<"1", "2", "3">>, "StandardSupportEnd", D20310405, SrcSmall)
EngineIdAtCapRow == [FallbackRow EXCEPT !.engine = EngineIdAtCap]
EdgeRow ==
    Row("postgres", <<"13", "23-rds", "20260819">>, "ExtendedSupportEnd",
        D20280331, SrcPostgresEdge)
PostgresRdsPatchRow ==
    Row("postgres", <<"11", "22-RDS", "20240208", "R2">>, "ExtendedSupportEnd",
        D20311005, SrcSmall)
OracleMrpRow ==
    Row("oracle-ee", <<"19", "0", "0", "0", "ru-2026-10", "mrp-2026-11", "r1">>,
        "ExtendedSupportEnd", D20311005, SrcSmall)
OracleMrpSameMonthRow == [OracleMrpRow EXCEPT !.parts[6] = "mrp-2026-10"]
OracleSpbRow ==
    Row("oracle-ee", <<"19", "0", "0", "0", "ru-2026-10", "spb-1", "r1">>,
        "ExtendedSupportEnd", D20320229, SrcSmall)
PostgresRevisionRow ==
    Row("postgres", <<"17", "2", "23-rds", "20260819">>, "ExtendedSupportEnd",
        D20280331, SrcSmall)
PostgresR2Row ==
    Row("postgres", <<"18", "4-R2">>, "StandardSupportEnd", D20300228, SrcSmall)
PostgresRThreePartRow ==
    Row("postgres", <<"17", "2", "4-R2">>, "StandardSupportEnd", D20310405, SrcPostgresRRevision)
PostgresRThreePartR3Row == [PostgresRThreePartRow EXCEPT !.parts[3] = "4-R3"]
PostgresRevisionAtCapRow == [PostgresR2Row EXCEPT !.parts = <<BigNum, "4-R10">>]
PostgresRevisionOverCapFixture ==
    Fixture([PostgresRevisionAtCapRow EXCEPT !.parts[2] = "4-R100"], "InvalidEngineVersion")
OracleMajorRow ==
    Row("oracle-ee", <<"19">>, "ExtendedSupportEnd", D20310405, SrcSmall)
OracleMajor21Row ==
    Row("oracle-ee", <<"21">>, "ExtendedSupportEnd", D20311005, SrcSmall)
OracleMajorLeadingZeroFixture ==
    Fixture(Row("oracle-ee", <<"021">>, "ExtendedSupportEnd", D20310405, SrcSmall), "InvalidEngineVersion")
CevCustomOracleRow ==
    Row("custom-oracle-ee", <<"19", "my_cev1">>, "ExtendedSupportEnd", D20310405, SrcSmall)
CevCustomOracleRecoveryRow ==
    Row("custom-oracle-ee-cdb", <<"19", "cdb_cev1">>, "StandardSupportEnd", D20311005, SrcSmall)
CevAtCapOracleRow ==
    Row("custom-oracle-ee", <<"19", CevAtCapSuffix>>, "ExtendedSupportEnd", D20311005, SrcSmall)
CevConsecutivePeriodRow ==
    Row("custom-oracle-ee", <<"19", "", "cdb_cev1">>, "ExtendedSupportEnd", D20311005, SrcSmall)
CevTrailingPeriodRow ==
    Row("custom-oracle-ee", <<"19", "">>, "ExtendedSupportEnd", D20311005, SrcSmall)
CevUppercaseRow ==
    Row("custom-oracle-ee", <<"19", "My_cev1">>, "ExtendedSupportEnd", D20311005, SrcSmall)
CevOverCapRow ==
    Row("custom-oracle-ee", <<"19", CevOverCapSuffix>>, "ExtendedSupportEnd", D20311005, SrcSmall)
PostgresRdsInvalidMonthFixture ==
    Fixture(Row("postgres", <<"11", "22-RDS", "20261319">>, "ExtendedSupportEnd", D20311005, SrcSmall),
        "InvalidEngineVersion")
PostgresRdsInvalidDayFixture ==
    Fixture(Row("postgres", <<"11", "22-RDS", "20260230">>, "ExtendedSupportEnd", D20311005, SrcSmall),
        "InvalidEngineVersion")
PostgresRdsZeroRevisionFixture ==
    Fixture(Row("postgres", <<"11", "22-RDS", "20240208", "R0">>, "ExtendedSupportEnd", D20311005, SrcSmall),
        "InvalidEngineVersion")
PostgresRdsLeadingZeroRevisionFixture ==
    Fixture(Row("postgres", <<"11", "22-RDS", "20240208", "R02">>, "ExtendedSupportEnd", D20311005, SrcSmall),
        "InvalidEngineVersion")
OracleMrpInvalidMonthFixture ==
    Fixture(Row("oracle-ee", <<"19", "0", "0", "0", "ru-2026-10", "mrp-2026-13", "r1">>,
        "ExtendedSupportEnd", D20311005, SrcSmall), "InvalidEngineVersion")
OracleMrpBeforeRuFixture ==
    Fixture(Row("oracle-ee", <<"19", "0", "0", "0", "ru-2026-10", "mrp-2026-02", "r1">>,
        "ExtendedSupportEnd", D20311005, SrcSmall), "InvalidEngineVersion")
OracleMrpPreviousMonthFixture ==
    Fixture([OracleMrpRow EXCEPT !.parts[6] = "mrp-2026-09"], "InvalidEngineVersion")
OracleSpbZeroRevisionFixture ==
    Fixture(Row("oracle-ee", <<"19", "0", "0", "0", "ru-2026-10", "spb-0", "r1">>,
        "ExtendedSupportEnd", D20311005, SrcSmall), "InvalidEngineVersion")
OracleDottedRow ==
    Row("oracle-ee", <<"19", "0", "0", "0">>, "ExtendedSupportEnd", D20310405, SrcSmall)
LeapRow == Row("mysql", <<"8", "4">>, "StandardSupportEnd", D20320229, SrcSmall)
Leap400Row == Row("mysql", <<"8", "4">>, "StandardSupportEnd", D20000229, SrcSmall)
KeyNearCapRow == Row("postgres", <<"17", BigNum>>, "StandardSupportEnd", D20300228, SrcSmall)
SourceNearCapRow == Row("postgres", <<"17", "2">>, "StandardSupportEnd", D20300228, SrcNearCap)
SourceAtCapRow == Row("postgres", <<"17", "2">>, "StandardSupportEnd", D20300228, SrcAtCapAscii)
SourceMultibyteRow == Row("postgres", <<"17", "2">>, "StandardSupportEnd", D20300228, SrcAtCapMultibyte)
SourceOverCapMultibyteRow == Row("postgres", <<"17", "2">>, "StandardSupportEnd", D20300228, SrcOverCapMultibyte)

EngineIdOverCapFixture ==
    Fixture([EngineIdAtCapRow EXCEPT !.engine = EngineIdOverCap], "InvalidEngineId")
UppercaseEngineFixture == Fixture([FallbackRow EXCEPT !.engine = "MySQL"], "InvalidEngineId")
PostgressAmbiguousFixture ==
    Fixture(Row("postgress", <<"8", "x">>, "StandardSupportEnd", D20310405, SrcSmall), "InvalidEngineId")
EmptyEngineFixture == Fixture(Row("", <<"17">>, "StandardSupportEnd", D20300228, SrcSmall), "InvalidEngineId")
HyphenEdgeEngineFixture == Fixture(Row("mysql-", <<"8", "4">>, "StandardSupportEnd", D20310405, SrcSmall), "InvalidEngineId")
UnknownEngineOnePartFixture == Fixture(Row("postgresql", <<"17">>, "StandardSupportEnd", D20300228, SrcSmall), "InvalidEngineVersion")
UnknownEngineTwoPartFixture == Fixture(Row("postgresql", <<"17", "2">>, "StandardSupportEnd", D20300228, SrcSmall), "AmbiguousEngineVersion")
FallbackFourPartFixture == Fixture([FallbackRow EXCEPT !.parts = Append(@, "4")], "InvalidEngineVersion")
AmbiguousXFixture == Fixture(Row("mysql", <<"8", "x">>, "StandardSupportEnd", D20310405, SrcSmall), "AmbiguousEngineVersion")
AmbiguousStarFixture == Fixture(Row("mysql", <<"8", "*">>, "StandardSupportEnd", D20310405, SrcSmall), "AmbiguousEngineVersion")
AmbiguousAnyFixture == Fixture(Row("mysql", <<"8", "AnY">>, "StandardSupportEnd", D20310405, SrcSmall), "AmbiguousEngineVersion")
MajorAmbiguousFixture ==
    Fixture([PostgresAmbiguityFirstRow EXCEPT !.parts[2] = "x"], "AmbiguousEngineVersion")
AmbiguousBeyondCountFixture == Fixture(Row("mysql", <<"8", "x", "0", "1">>, "StandardSupportEnd", D20310405, SrcSmall), "AmbiguousEngineVersion")
MalformedFixture == Fixture(Row("mysql", <<"8", "4", "two">>, "StandardSupportEnd", D20310405, SrcSmall), "InvalidEngineVersion")
EmptyVersionFixture == Fixture(Row("mysql", <<"">>, "StandardSupportEnd", D20310405, SrcSmall), "InvalidEngineVersion")
LeadingZeroFixture == Fixture(Row("mysql", <<"08", "4">>, "StandardSupportEnd", D20310405, SrcSmall), "InvalidEngineVersion")
FourPartMysqlFixture == Fixture(Row("mysql", <<"8", "4", "0", "1">>, "StandardSupportEnd", D20310405, SrcSmall), "InvalidEngineVersion")
MajorOnlyMysqlFixture == Fixture(Row("mysql", <<"8">>, "StandardSupportEnd", D20310405, SrcSmall), "InvalidEngineVersion")
AmbiguousAuroraPostgresFixture == Fixture(Row("aurora-postgresql", <<"17", "x">>, "StandardSupportEnd", D20300228, SrcSmall), "AmbiguousEngineVersion")
OnePartMariadbFixture == Fixture(Row("mariadb", <<"10">>, "StandardSupportEnd", D20261231, SrcSmall), "InvalidEngineVersion")
FourPartMariadbFixture == Fixture(Row("mariadb", <<"10", "6", "28", "1">>, "StandardSupportEnd", D20261231, SrcSmall), "InvalidEngineVersion")
MysqlRdsNoStampFixture == Fixture(Row("mysql", <<"8", "0", "46-RDS">>, "ExtendedSupportEnd", D20270731, SrcSmall), "InvalidEngineVersion")
MysqlRdsShortStampFixture == Fixture(Row("mysql", <<"8", "0", "46-RDS", "2026081">>, "ExtendedSupportEnd", D20270731, SrcSmall), "InvalidEngineVersion")
MysqlRdsLongStampFixture == Fixture(Row("mysql", <<"8", "0", "46-RDS", "202612020">>, "ExtendedSupportEnd", D20271231, SrcSmall), "InvalidEngineVersion")
MysqlRdsInvalidStampFixture == Fixture(Row("mysql", <<"8", "0", "46-RDS", "20260230">>, "ExtendedSupportEnd", D20270731, SrcSmall), "InvalidEngineVersion")
MysqlRdsTrailingPartFixture == Fixture(Row("mysql", <<"8", "0", "46-RDS", "20261202", "0">>, "ExtendedSupportEnd", D20271231, SrcSmall), "InvalidEngineVersion")
MysqlRdsWrongCaseFixture == Fixture(Row("mysql", <<"8", "0", "46-rds", "20261202">>, "ExtendedSupportEnd", D20271231, SrcSmall), "InvalidEngineVersion")
MysqlR5WrongCaseFixture == Fixture(Row("mysql", <<"8", "4", "13", "r5">>, "StandardSupportEnd", D20310405, SrcSmall), "InvalidEngineVersion")
MysqlR5TrailingFixture == Fixture(Row("mysql", <<"8", "4", "13", "R5", "extra">>, "StandardSupportEnd", D20310405, SrcSmall), "InvalidEngineVersion")
MysqlPatchR02Fixture == Fixture([MysqlPatchR2Row EXCEPT !.parts[4] = "R02"], "InvalidEngineVersion")
MysqlRdsR02Fixture == Fixture([MysqlRdsR2Row EXCEPT !.parts[5] = "R02"], "InvalidEngineVersion")
MysqlRdsR2WrongCaseFixture == Fixture(Row("mysql", <<"5", "7", "44-RDS", "20240208", "r2">>, "ExtendedSupportEnd", D20311005, SrcSmall), "InvalidEngineVersion")
MysqlRdsR2TrailingFixture == Fixture(Row("mysql", <<"5", "7", "44-RDS", "20240208", "R2", "extra">>, "ExtendedSupportEnd", D20311005, SrcSmall), "InvalidEngineVersion")
AuroraMysqlMalformedMinorFixture == Fixture(Row("aurora-mysql", <<"3", "004", "0">>, "StandardSupportEnd", D20310405, SrcSmall), "InvalidEngineVersion")
AuroraMysqlMissingPatchFixture == Fixture(Row("aurora-mysql", <<"3", "04", "0", "0">>, "StandardSupportEnd", D20261031, SrcSmall), "InvalidEngineVersion")
AuroraMysqlBareHotfixNeighborFixture ==
    Fixture([AuroraMysqlBareHotfixRow EXCEPT !.parts[4] = "2"], "InvalidEngineVersion")
AuroraMysqlPrefixedHotfixNeighborFixture ==
    Fixture([AuroraMysqlPrefixedHotfixRow EXCEPT !.parts[7] = "2"], "InvalidEngineVersion")
AuroraMysql84WrongOuterMinorFixture ==
    Fixture(Row("aurora-mysql", <<"8", "5", "mysql_aurora", "8", "4", "7">>,
        "StandardSupportEnd", D20310405, SrcSmall), "InvalidEngineVersion")
AuroraMysql84WrongMinorFixture ==
    Fixture(Row("aurora-mysql", <<"8", "4", "mysql_aurora", "8", "5", "7">>,
        "StandardSupportEnd", D20310405, SrcSmall), "InvalidEngineVersion")
AuroraMysql84PaddedMinorFixture ==
    Fixture(Row("aurora-mysql", <<"8", "4", "mysql_aurora", "8", "04", "7">>,
        "StandardSupportEnd", D20310405, SrcSmall), "InvalidEngineVersion")
AuroraMysqlCrossedVersions ==
    {<<"5", "7", "mysql_aurora", "3", "04", "0">>,
     <<"5", "7", "mysql_aurora", "3", "05", "0", "1">>,
     <<"5", "7", "mysql_aurora", "8", "4", "7">>,
     <<"8", "0", "mysql_aurora", "2", "12", "4">>,
     <<"8", "0", "mysql_aurora", "2", "12", "0", "1">>,
     <<"8", "0", "mysql_aurora", "8", "4", "7">>,
     <<"8", "0", "mysql_aurora", "8", "04", "7">>,
     <<"8", "4", "mysql_aurora", "2", "12", "4">>,
     <<"8", "4", "mysql_aurora", "2", "12", "0", "1">>,
     <<"8", "4", "mysql_aurora", "3", "04", "0">>,
     <<"8", "4", "mysql_aurora", "3", "05", "0", "1">>}
AuroraMysqlCrossedFixtures ==
    {Fixture(Row("aurora-mysql", parts, "StandardSupportEnd", D20310405, SrcSmall),
             "InvalidEngineVersion") : parts \in AuroraMysqlCrossedVersions}
AuroraMysql84ExtraPartFixture ==
    Fixture(Row("aurora-mysql", <<"8", "4", "mysql_aurora", "8", "4", "7", "extra">>,
        "StandardSupportEnd", D20310405, SrcSmall), "InvalidEngineVersion")
AuroraPostgresLimitlessCaseFixture == Fixture(Row("aurora-postgresql", <<"16", "11-Limitless">>, "StandardSupportEnd", D20260228, SrcSmall), "InvalidEngineVersion")
AuroraPostgresLimitlessTrailingFixture == Fixture(Row("aurora-postgresql", <<"16", "11-limitless-extra">>, "StandardSupportEnd", D20260228, SrcSmall), "InvalidEngineVersion")
AuroraPostgresLimitlessDottedFixture == Fixture(Row("aurora-postgresql", <<"16", "11", "2-limitless">>, "StandardSupportEnd", D20260228, SrcSmall), "InvalidEngineVersion")
AmbiguousAtCapFixture == Fixture(Row("postgres", <<"17", HugeNum, "x">>, "StandardSupportEnd", D20300228, SrcSmall), "AmbiguousEngineVersion")
RevisionNoStampFixture == Fixture(Row("postgres", <<"13", "23-rds">>, "ExtendedSupportEnd", D20280331, SrcSmall), "InvalidEngineVersion")
RevisionShortStampFixture == Fixture(Row("postgres", <<"13", "23-rds", "2026081">>, "ExtendedSupportEnd", D20280331, SrcSmall), "InvalidEngineVersion")
RevisionTrailingPartFixture == Fixture(Row("postgres", <<"13", "23-rds", "20260819", "1">>, "ExtendedSupportEnd", D20280331, SrcSmall), "InvalidEngineVersion")
PostgresFourPlainFixture == Fixture(Row("postgres", <<"17", "2", "3", "4">>, "StandardSupportEnd", D20300228, SrcSmall), "InvalidEngineVersion")
PostgresR2LowercaseFixture == Fixture(Row("postgres", <<"18", "4-r2">>, "StandardSupportEnd", D20300228, SrcSmall), "InvalidEngineVersion")
PostgresRThreePartLowercaseFixture ==
    Fixture(Row("postgres", <<"17", "2", "4-r2">>, "StandardSupportEnd", D20300228, SrcSmall), "InvalidEngineVersion")
PostgresRThreePartR02Fixture ==
    Fixture([PostgresRThreePartRow EXCEPT !.parts[3] = "4-R02"], "InvalidEngineVersion")
PostgresR2MissingDigitsFixture == Fixture(Row("postgres", <<"18", "4-R">>, "StandardSupportEnd", D20300228, SrcSmall), "InvalidEngineVersion")
PostgresR2NonnumericFixture == Fixture(Row("postgres", <<"18", "4-Rx">>, "StandardSupportEnd", D20300228, SrcSmall), "InvalidEngineVersion")
PostgresR2LeadingZeroMinorFixture == Fixture(Row("postgres", <<"18", "04-R2">>, "StandardSupportEnd", D20300228, SrcSmall), "InvalidEngineVersion")
PostgresR2TrailingFixture == Fixture(Row("postgres", <<"18", "4-R2x">>, "StandardSupportEnd", D20300228, SrcSmall), "InvalidEngineVersion")
PostgresR2ExtraPartFixture == Fixture(Row("postgres", <<"18", "4-R2", "0">>, "StandardSupportEnd", D20300228, SrcSmall), "InvalidEngineVersion")
PostgresRZeroFixture == Fixture(Row("postgres", <<"18", "4-R0">>, "StandardSupportEnd", D20300228, SrcSmall), "InvalidEngineVersion")
PostgresRLeadingZeroFixture == Fixture(Row("postgres", <<"18", "4-R02">>, "StandardSupportEnd", D20300228, SrcSmall), "InvalidEngineVersion")
PostgresCalendarKeyNearCapRow == [KeyNearCapRow EXCEPT !.parts = Append(@, "7")]
PostgresCalendarKeyAtCapRow == [KeyNearCapRow EXCEPT !.parts = Append(@, "77")]
PostgresCalendarKeyOverCapRow == [KeyNearCapRow EXCEPT !.parts = Append(@, "777")]
PostgresCalendarKeyOverCapFixture == Fixture(PostgresCalendarKeyOverCapRow, "InvalidEngineVersion")
KeyOverCapFixture == Fixture([KeyNearCapRow EXCEPT !.parts = Append(@, BigNum)], "InvalidEngineVersion")
KeyOverCapAmbiguousFixture == Fixture([KeyOverCapFixture.input EXCEPT !.parts = Append(@, "x")], "InvalidEngineVersion")
UnsupportedKindFixture == Fixture(Row("mysql", <<"8", "4">>, "Block", D20310405, SrcSmall), "UnsupportedMilestoneKind")
DeprecationKindFixture == Fixture(Row("mysql", <<"8", "4">>, "Deprecation", D20310405, SrcSmall), "UnsupportedMilestoneKind")
KindBeforeDateFixture == Fixture(Row("mariadb", <<"10", "6">>, "Deprecation", D20310230, SrcSmall), "UnsupportedMilestoneKind")
InvalidDateFixture == Fixture(Row("mysql", <<"8", "4">>, "StandardSupportEnd", D20310230, SrcSmall), "InvalidDate")
NonLeapDateFixture == Fixture(Row("mysql", <<"8", "4">>, "StandardSupportEnd", D20310229, SrcSmall), "InvalidDate")
CenturyLeapDateFixture == Fixture(Row("mysql", <<"8", "4">>, "StandardSupportEnd", D21000229, SrcSmall), "InvalidDate")
ZeroMonthDateFixture == Fixture(Row("mysql", <<"8", "4">>, "StandardSupportEnd", D20310010, SrcSmall), "InvalidDate")
Month13DateFixture == Fixture(Row("mysql", <<"8", "4">>, "StandardSupportEnd", D20311301, SrcSmall), "InvalidDate")
ShortDateFixture == Fixture(Row("mysql", <<"8", "4">>, "StandardSupportEnd", D20310405SHORT, SrcSmall), "InvalidDate")
April31DateFixture == Fixture(Row("mysql", <<"8", "4">>, "StandardSupportEnd", D20310431, SrcSmall), "InvalidDate")
MissingSourceFixture == Fixture(Row("mysql", <<"8", "4">>, "StandardSupportEnd", D20310405, SrcEmpty), "MissingSourceId")
OverCapSourceFixture == Fixture(Row("mysql", <<"8", "4">>, "StandardSupportEnd", D20310405, SrcOverCap), "SourceIdTooLong")
OverCapMultibyteFixture == Fixture(Row("mysql", <<"8", "4">>, "StandardSupportEnd", D20310405, SrcOverCapMultibyte), "SourceIdTooLong")
DateBeforeSourceFixture == Fixture(Row("mysql", <<"8", "4">>, "StandardSupportEnd", D20310230, SrcOverCap), "InvalidDate")

CommercialRow(engine, parts, date) == Row(engine, parts, "ExtendedSupportEnd", date, SrcSmall)
CustomSqlServerCev15Row ==
    CommercialRow("custom-sqlserver-ee", <<"15", "00", "4249", "2", "my_cevtest">>, D20311005)
CustomSqlServerCev16Row ==
    Row("custom-sqlserver-ee", <<"16", "00", "4215", "2", "my_cev1">>,
        "StandardSupportEnd", D20310405, SrcSmall)
CustomSqlServerCevMultipartRow ==
    CommercialRow("custom-sqlserver-web", <<"16", "00", "4215", "2", "my_cev1", "release-2">>, D20311005)
SqlServerDevEeCevRow == [CustomSqlServerCev16Row EXCEPT !.engine = "sqlserver-dev-ee"]
SqlServerDevSeCevRow ==
    Row("sqlserver-dev-se", <<"17", "00", "4075", "5", "cev-dev-se-ss2025-cu8">>,
        "StandardSupportEnd", D20310405, SrcSmall)
SqlServerBoundaryRow(engine, suffix) ==
    [CustomSqlServerCev16Row EXCEPT !.engine = engine, !.parts[5] = suffix]
SqlServer61ByteTagRow ==
    SqlServerBoundaryRow("sqlserver-ee", SqlServerVTagOverDeveloperCevCapSuffix)
SqlServer61ByteTagFixture == Fixture(SqlServer61ByteTagRow, "none")
SqlServerBoundaryRejection(engine, suffix) ==
    Fixture(SqlServerBoundaryRow(engine, suffix), "InvalidEngineVersion")
CustomSqlServerCevAtCapRow == SqlServerBoundaryRow("custom-sqlserver-ee", SqlServerCevAtCapSuffix)
CustomSqlServerCevOverCapFixture == SqlServerBoundaryRejection("custom-sqlserver-ee", SqlServerCevOverCapSuffix)
SqlServerDeveloperCevAtCapRow(engine) ==
    [SqlServerDevSeCevRow EXCEPT !.engine = engine, !.parts[5] = SqlServerDeveloperCevAtCapSuffix]
SqlServerDeveloperCevOverCapFixture(engine) ==
    Fixture([SqlServerDeveloperCevAtCapRow(engine) EXCEPT !.parts[5] = SqlServerDeveloperCevOverCapSuffix],
        "InvalidEngineVersion")
SqlServerTagBoundarySuffixes == {SqlServerVTagAtCevCapSuffix, SqlServerVTagOverCevCapSuffix}
SqlServerBoundaryAcceptedRows ==
    {SqlServer61ByteTagRow}
    \cup {SqlServerBoundaryRow("sqlserver-ee", suffix) : suffix \in SqlServerTagBoundarySuffixes}
    \cup {SqlServerBoundaryRow("sqlserver-dev-ee", suffix) :
          suffix \in SqlServerTagBoundarySuffixes \cup {SqlServerCevAtCapSuffix, SqlServerCevOverCapSuffix}}
    \cup {SqlServerDeveloperCevAtCapRow(engine) : engine \in DeveloperSqlServerEngines}
    \cup {CustomSqlServerCevAtCapRow, SqlServerBoundaryRow("custom-sqlserver-ee", SqlServerVTagAtCevCapSuffix)}
SqlServerBoundaryRejectedFixtures ==
    {SqlServerBoundaryRejection("sqlserver-ee", suffix) : suffix \in {SqlServerCevAtCapSuffix, SqlServerCevOverCapSuffix}}
    \cup {SqlServerDeveloperCevOverCapFixture(engine) : engine \in DeveloperSqlServerEngines}
    \cup {SqlServerBoundaryRejection("custom-sqlserver-ee", SqlServerVTagOverCevCapSuffix),
          CustomSqlServerCevOverCapFixture}
CustomSqlServerCevEmptySegmentFixture ==
    Fixture([CustomSqlServerCevMultipartRow EXCEPT !.parts = <<"16", "00", "4215", "2", "my_cev1", "", "release-2">>],
            "InvalidEngineVersion")
CustomSqlServerCevUppercaseFixture ==
    Fixture([CustomSqlServerCev16Row EXCEPT !.parts[5] = "My_cev1"], "InvalidEngineVersion")
CustomSqlServerCevManagedFixture ==
    Fixture([CustomSqlServerCev16Row EXCEPT !.engine = "sqlserver-ee"], "InvalidEngineVersion")
OracleRurR1Row == CommercialRow("oracle-ee", <<"19", "0", "0", "0", "ru-2024-04", "rur-2024-04", "r1">>, D20311005)
OracleRurR2Row == [OracleRurR1Row EXCEPT !.parts[7] = "r2"]
CustomOracleReleaseRow == [OracleRurR1Row EXCEPT !.engine = "custom-oracle-ee",
    !.kind = "StandardSupportEnd", !.date = D20310405,
    !.source = AsciiSource("rds:custom-oracle-ee:19.0.0.0.ru-2024-04.rur-2024-04.r1:standard")]
CustomOracleReleaseNeighbor(ru, release, source) ==
    Row("custom-oracle-ee", <<"19", "0", "0", "0", ru, release, "r1">>, "ExtendedSupportEnd", D20311005,
        AsciiSource(source))
CustomOracleMalformedReleaseFixture == Fixture(CustomOracleReleaseNeighbor("ru-2024-13", "rur-2024-04",
    "rds:custom-oracle-ee:19.0.0.0.ru-2024-13.rur-2024-04.r1:extended"), "InvalidEngineVersion")
CustomOracleSwappedTagsFixture == Fixture(CustomOracleReleaseNeighbor("rur-2024-04", "ru-2024-04",
    "rds:custom-oracle-ee:swapped-ru-rur:extended"), "InvalidEngineVersion")
CustomOracleDisplacedRuFixture == Fixture([CustomOracleMalformedReleaseFixture.input EXCEPT
    !.parts = <<"19", "0", "0", "0", "bad", "ru-2024-04", "rur-2024-04", "r1">>,
    !.source = AsciiSource("rds:custom-oracle-ee:19.0.0.0.bad.ru-2024-04.rur-2024-04.r1:extended")],
    "InvalidEngineVersion")
CustomOracleDisplacedRurFixture == Fixture([CustomOracleMalformedReleaseFixture.input EXCEPT
    !.parts = <<"19", "0", "0", "0", "extra", "rur-2024-04", "r1">>,
    !.source = AsciiSource("rds:custom-oracle-ee:19.0.0.0.extra.rur-2024-04.r1:extended")],
    "InvalidEngineVersion")
CustomOracleReleaseRecoveryRow == CustomOracleReleaseNeighbor("ru-2024-05", "rur-2024-05",
    "rds:custom-oracle-ee:19.0.0.0.ru-2024-05.rur-2024-05.r1:extended")
CustomOracleReleasePaths ==
    {<<CustomOracleMalformedReleaseFixture, "custom-oracle-malformed-release">>,
     <<CustomOracleSwappedTagsFixture, "custom-oracle-swapped-tags">>,
     <<CustomOracleDisplacedRuFixture, "custom-oracle-displaced-ru">>,
     <<CustomOracleDisplacedRurFixture, "custom-oracle-displaced-rur">>}
CustomOracleReleaseRejections == {path[1] : path \in CustomOracleReleasePaths}
CustomOracleReleaseRecoveryCases == {path[2] : path \in CustomOracleReleasePaths}
ReleaseFixtureSources ==
    {LegacyAuroraConsumerRow.source, LegacyAuroraCaseFixture.input.source, LegacyAuroraRecoveryRow.source,
     CustomOracleReleaseRow.source, CustomOracleReleaseRecoveryRow.source}
    \cup {fixture.input.source : fixture \in CustomOracleReleaseRejections}
OracleRurPaddedRevisionFixture ==
    Fixture([OracleRurR2Row EXCEPT !.parts[7] = "r02"], "InvalidEngineVersion")
CommercialRows ==
    {CommercialRow("oracle-ee", <<"19", "0", "0", "0">>, D20310405),
     OracleRurR1Row, OracleRurR2Row, CustomOracleReleaseRow, CustomOracleReleaseRecoveryRow,
     CommercialRow("oracle-se2", <<"12", "1", "0", "2", "v20">>, D20311005),
     CommercialRow("custom-oracle-ee-cdb", <<"19", "0", "0", "0", "ru-2024-04", "rur-2024-04", "r1">>, D20311005),
     CommercialRow("custom-oracle-ee", <<"19", "0", "0">>, D20310405),
     CevCustomOracleRow,
     CevCustomOracleRecoveryRow,
     CevAtCapOracleRow,
     CommercialRow("sqlserver-se", <<"16", "00">>, D20310405),
     CommercialRow("sqlserver-se", <<"16", "00", "4095", "4">>, D20271231),
     CommercialRow("sqlserver-se", <<"16", "00", "4095", "4", "v1">>, D20311005),
     CommercialRow("custom-sqlserver-ee", <<"15", "00", "4073", "23", "v1">>, D20311005),
     CommercialRow("custom-sqlserver-ee", <<"15", "00", "4073", "23", "v1", "1">>, D20311005),
     CustomSqlServerCev15Row, CustomSqlServerCev16Row, CustomSqlServerCevMultipartRow,
     SqlServerDevEeCevRow, SqlServerDevSeCevRow,
     CommercialRow("db2-se", <<"11", "5">>, D20310405),
     CommercialRow("db2-se", <<"11", "5", "9", "0">>, D20271231),
     CommercialRow("db2-se", <<"11", "5", "9", "0", "sb00000000", "r1">>, D20311005)}
    \cup SqlServerBoundaryAcceptedRows
BadCommercialVersion(engine, parts) ==
    Fixture(CommercialRow(engine, parts, D20311005), "InvalidEngineVersion")
CommercialRejections ==
    {BadCommercialVersion("oracle-ee", <<"19", "0", "0">>),
     BadCommercialVersion("oracle-ee", <<"19", "0", "0", "0", "">>),
     BadCommercialVersion("oracle-ee", <<"19", "00", "0", "0">>),
     BadCommercialVersion("oracle-ee", <<"19", "0", "0", "0", "v">>),
     BadCommercialVersion("oracle-ee", <<"19", "0", "0", "0", "ru-2024-13", "rur-2024-04", "r1">>),
     BadCommercialVersion("custom-oracle-ee-cdb", <<"19", "0", "0", "0", "ru-2024-04", "rur-2024-04">>),
     BadCommercialVersion("custom-oracle-ee-cdb", <<"19", "0", "0", "0", "ru-2024-04", "rur-2024-04", "r1", "extra">>),
     Fixture(CevConsecutivePeriodRow, "InvalidEngineVersion"),
     Fixture(CevTrailingPeriodRow, "InvalidEngineVersion"),
     Fixture([CevCustomOracleRow EXCEPT !.parts = Append(@, "")], "InvalidEngineVersion"),
     Fixture(CevUppercaseRow, "InvalidEngineVersion"),
     Fixture(CevOverCapRow, "InvalidEngineVersion"),
     BadCommercialVersion("oracle-ee-cdb", <<"19", "0", "0", "0", "ru-2024-04", "rur-2024-04">>),
     BadCommercialVersion("oracle-ee-cdb", <<"19", "0", "0", "0", "ru-2024-04", "rur-2024-04", "r1", "extra">>),
     BadCommercialVersion("sqlserver-se", <<"16", "0">>),
     BadCommercialVersion("sqlserver-se", <<"16", "00", "">>),
     BadCommercialVersion("sqlserver-se", <<"16", "00", "4095", "4", "v">>),
     BadCommercialVersion("sqlserver-se", <<"16", "00", "4095", "4", "V1">>),
     BadCommercialVersion("sqlserver-se", <<"15", "00", "4073", "23", "v1", "1">>),
     CustomSqlServerCevUppercaseFixture, CustomSqlServerCevManagedFixture,
     CustomSqlServerCevEmptySegmentFixture,
     BadCommercialVersion("db2-se", <<"11", "5", "9">>),
     BadCommercialVersion("db2-se", <<"11", "5", "9", "0", "sb00000000">>),
     BadCommercialVersion("db2-se", <<"11", "5", "9", "0", "sb", "r1">>),
     BadCommercialVersion("db2-se", <<"11", "5", "9", "0", "sb00000000", "r1", "extra">>),
     Fixture(CommercialRow("db2-se", <<"11", "5", "9", "0", "sb00000000", "r1", "x">>, D20311005),
             "AmbiguousEngineVersion")}
    \cup SqlServerBoundaryRejectedFixtures \cup CustomOracleReleaseRejections

SuccessfulFixtures ==
    {Fixture(HappyRow, "none"), Fixture(HappyReplayRow, "none"), Fixture(AuroraPostgresMajorRow, "none"),
     Fixture(AuroraPostgresDottedRow, "none"), Fixture(PostgresDottedRow, "none"),
     Fixture(PostgresAmbiguityFirstRow, "none"), Fixture(PostgresAmbiguityRecoveryRow, "none"),
     Fixture(MysqlMajorRow, "none"), Fixture(MysqlPatchRow, "none"),
     Fixture(MysqlRds20260624Row, "none"), Fixture(MysqlRds20261202Row, "none"),
     Fixture(MysqlR5Row, "none"), Fixture(MysqlPatchR2Row, "none"), Fixture(MysqlRdsR2Row, "none"),
      Fixture(AuroraMysqlMinorRow, "none"), Fixture(AuroraMysqlBarePatchRow, "none"),
      Fixture(AuroraMysqlLegacyRow, "none"), Fixture(LegacyAuroraRow, "none"),
      Fixture(LegacyAuroraConsumerRow, "none"), Fixture(LegacyAuroraRecoveryRow, "none"),
      Fixture(AuroraMysql211BareRow, "none"), Fixture(AuroraMysql211PrefixedRow, "none"),
      Fixture(AuroraMysql211BareRecoveryRow, "none"), Fixture(AuroraMysql211PrefixedRecoveryRow, "none"),
      Fixture(AuroraMysql212BareRecoveryRow, "none"), Fixture(AuroraMysql212PrefixedRecoveryRow, "none"),
     Fixture(AuroraMysql212BareHotfixRow, "none"), Fixture(AuroraMysql212PrefixedHotfixRow, "none"),
      Fixture(AuroraMysqlBareHotfixRow, "none"), Fixture(AuroraMysqlPrefixedHotfixRow, "none"),
      Fixture(CevCustomOracleRow, "none"), Fixture(CevCustomOracleRecoveryRow, "none"),
      Fixture(CevAtCapOracleRow, "none"),
     Fixture(AuroraMysql84Row, "none"), Fixture(AuroraMysql84RecoveryRow, "none"),
     Fixture(AuroraMysql84BareHotfixRow, "none"), Fixture(AuroraMysql84BareHotfixTwoRow, "none"),
     Fixture(AuroraPostgresLimitlessRow, "none"), Fixture(MariadbTrackRow, "none"),
     Fixture(MariadbPatchRow, "none"), Fixture(FallbackRow, "none"), Fixture(EdgeRow, "none"),
     Fixture(PostgresRevisionRow, "none"), Fixture(PostgresR2Row, "none"),
     Fixture(PostgresRdsPatchRow, "none"), Fixture(OracleMrpRow, "none"),
     Fixture(OracleMrpSameMonthRow, "none"), Fixture(OracleSpbRow, "none"),
     Fixture(PostgresRThreePartRow, "none"), Fixture(PostgresRThreePartR3Row, "none"),
     Fixture(PostgresRevisionAtCapRow, "none"),
     Fixture(OracleMajorRow, "none"), Fixture(OracleMajor21Row, "none"),
     Fixture(LeapRow, "none"), Fixture(Leap400Row, "none"),
     Fixture(KeyNearCapRow, "none"), Fixture(PostgresCalendarKeyNearCapRow, "none"),
     Fixture(PostgresCalendarKeyAtCapRow, "none"),
     Fixture(EngineIdAtCapRow, "none"), Fixture(SourceNearCapRow, "none"),
     Fixture(SourceAtCapRow, "none"), Fixture(SourceMultibyteRow, "none")}
    \cup {Fixture(row, "none") : row \in CommercialRows}
RejectionFixtures ==
    {EngineIdOverCapFixture, UppercaseEngineFixture, EmptyEngineFixture, HyphenEdgeEngineFixture,
     UnknownEngineOnePartFixture, UnknownEngineTwoPartFixture, FallbackFourPartFixture, PostgressAmbiguousFixture,
     AmbiguousXFixture, LegacyAuroraCaseFixture,
     AmbiguousStarFixture, AmbiguousAnyFixture, MajorAmbiguousFixture,
     AmbiguousBeyondCountFixture, MalformedFixture, EmptyVersionFixture, LeadingZeroFixture,
     FourPartMysqlFixture, MajorOnlyMysqlFixture, AmbiguousAuroraPostgresFixture,
     OnePartMariadbFixture, FourPartMariadbFixture, MysqlRdsNoStampFixture, MysqlRdsShortStampFixture, MysqlRdsLongStampFixture, MysqlRdsInvalidStampFixture,
     MysqlRdsTrailingPartFixture,
     MysqlRdsWrongCaseFixture, MysqlR5WrongCaseFixture, MysqlR5TrailingFixture,
     MysqlPatchR02Fixture, MysqlRdsR02Fixture,
      MysqlRdsR2WrongCaseFixture, MysqlRdsR2TrailingFixture, AuroraMysqlMalformedMinorFixture,
       AuroraMysqlBareHotfixNeighborFixture, AuroraMysqlPrefixedHotfixNeighborFixture,
      AuroraMysql211BareExtraPartFixture, AuroraMysql211PrefixedExtraPartFixture,
      AuroraMysql212BareHotfixNeighborFixture, AuroraMysql212PrefixedHotfixNeighborFixture,
      AuroraMysql84WrongOuterMinorFixture, AuroraMysql84WrongMinorFixture,
      AuroraMysql84PaddedMinorFixture, AuroraMysql84PaddedPatchFixture, AuroraMysql84ExtraPartFixture,
      AuroraMysql84BareHotfixNeighborFixture,
      AuroraPostgresLimitlessCaseFixture, AuroraPostgresLimitlessTrailingFixture,
     AuroraPostgresLimitlessDottedFixture, AuroraMysqlMissingPatchFixture, AmbiguousAtCapFixture,
     RevisionNoStampFixture, RevisionShortStampFixture, RevisionTrailingPartFixture,
      PostgresFourPlainFixture, PostgresR2LowercaseFixture, PostgresRThreePartLowercaseFixture,
      OracleMajorLeadingZeroFixture, PostgresRThreePartR02Fixture,
      PostgresRdsInvalidMonthFixture, PostgresRdsInvalidDayFixture, PostgresRdsZeroRevisionFixture,
      PostgresRdsLeadingZeroRevisionFixture, OracleMrpInvalidMonthFixture, OracleMrpBeforeRuFixture,
      OracleMrpPreviousMonthFixture,
      OracleSpbZeroRevisionFixture, OracleRurPaddedRevisionFixture, PostgresRevisionOverCapFixture,
     PostgresR2MissingDigitsFixture,
     PostgresR2NonnumericFixture, PostgresR2LeadingZeroMinorFixture, PostgresR2TrailingFixture,
     PostgresR2ExtraPartFixture, PostgresRZeroFixture, PostgresRLeadingZeroFixture,
     PostgresCalendarKeyOverCapFixture, KeyOverCapFixture, KeyOverCapAmbiguousFixture,
     UnsupportedKindFixture, DeprecationKindFixture, KindBeforeDateFixture, InvalidDateFixture,
     NonLeapDateFixture, CenturyLeapDateFixture, ZeroMonthDateFixture, Month13DateFixture,
     ShortDateFixture, April31DateFixture, MissingSourceFixture, OverCapSourceFixture,
     OverCapMultibyteFixture, DateBeforeSourceFixture}
    \cup CommercialRejections \cup AuroraMysqlCrossedFixtures
Fixtures == SuccessfulFixtures \cup RejectionFixtures
Rows == {fixture.input : fixture \in Fixtures}
NoCalendarTarget == CalendarTarget(NoRow)
CalendarTargets == {CalendarTarget(row) : row \in Rows} \cup {NoCalendarTarget}

MajorOnlyRejectingError(row) ==
    IF row.engine = "postgres" /\ Len(row.parts) = 1 THEN "InvalidEngineVersion" ELSE ErrorFor(row)
AuroraMajorRejectingError(row) ==
    IF row.engine = "aurora-postgresql" /\ Len(row.parts) = 1 THEN "InvalidEngineVersion"
    ELSE ErrorFor(row)
LooseTrackError(row) ==
    IF row.engine \in {"mysql", "mariadb", "aurora-postgresql"}
       /\ Len(row.parts) = 1 /\ IsCanonical(row.parts[1]) THEN "none" ELSE ErrorFor(row)
NoAmbiguityError(row) ==
    IF ~FixtureEngineAdmitted(row.engine) THEN "InvalidEngineId"
    ELSE IF KeyLen(row.parts) > MaxCalendarKeyBytes THEN "InvalidEngineVersion"
    ELSE IF VersionErrorWithoutAmbiguity(row.engine, row.parts) # "none" THEN
        VersionErrorWithoutAmbiguity(row.engine, row.parts)
    ELSE IF ~(row.kind \in SupportedKinds) THEN "UnsupportedMilestoneKind"
    ELSE IF ~DateOk(row.date) THEN "InvalidDate"
    ELSE IF row.source.bytes = 0 THEN "MissingSourceId"
    ELSE IF ~SourceOk(row.source) THEN "SourceIdTooLong"
    ELSE "none"
CharCapError(row) ==
    IF KeyErrorFor(row.engine, row.parts) # "none" THEN KeyErrorFor(row.engine, row.parts)
    ELSE IF ~(row.kind \in SupportedKinds) THEN "UnsupportedMilestoneKind"
    ELSE IF ~DateOk(row.date) THEN "InvalidDate"
    ELSE IF row.source.chars = 0 THEN "MissingSourceId"
    ELSE IF row.source.chars > MaxSourceBytes THEN "SourceIdTooLong"
    ELSE "none"
MergedVersion(row) ==
    IF Len(row.parts) = 3 /\ row.parts[3] = "0" THEN <<row.parts[1], row.parts[2]>> ELSE row.parts
MysqlRdsWithoutStampError(parts) ==
    IF Len(parts) = 3 /\ IsCanonical(parts[1]) /\ IsCanonical(parts[2])
       /\ parts[3] = "46-RDS" THEN "none" ELSE MysqlVersionError(parts)
MysqlRdsStampIgnoringDate(row) ==
    IF row.engine = "mysql" /\ Len(row.parts) = 4 /\ row.parts[3] = "46-RDS"
       /\ row.parts[4] = "20261202" THEN D20270731 ELSE row.date
StampIgnoringLength(parts) ==
    IF Len(parts) >= 2 THEN Part(parts[1]).len + 1 + Part(parts[2]).len ELSE KeyLen(parts)

NoMilestones == [standard |-> "absent", extended |-> "absent"]
MilestoneValues == {"absent"} \cup {date.text : date \in DateFixtures}

VARIABLES phase, attempts, successes, currentFixture, outcome, error, published, firstPublication,
          milestones, calendarTarget, recoveryCase, consumerHistory
vars == <<phase, attempts, successes, currentFixture, outcome, error, published, firstPublication,
          milestones, calendarTarget, recoveryCase, consumerHistory>>
PublicationCleared == published = NoRow /\ calendarTarget = NoCalendarTarget /\ milestones = NoMilestones
FirstPublicationCount(row) ==
    IF row \in {PostgresAmbiguityFirstRow, AuroraMysql84Row, CustomOracleReleaseRow, LegacyAuroraConsumerRow}
    THEN 1 ELSE 2
LegacyAuroraFirstRows == {LegacyAuroraRow, LegacyAuroraConsumerRow}
RecoveryCaseFor(first, fixture, decisionError) ==
    IF first = PostgresAmbiguityFirstRow /\ fixture = MajorAmbiguousFixture
        /\ decisionError = "AmbiguousEngineVersion" THEN "major-ambiguity"
    ELSE IF first = PostgresRThreePartRow /\ fixture = PostgresRThreePartR02Fixture
        /\ decisionError = "InvalidEngineVersion" THEN "postgres-r02"
    ELSE IF first = AuroraMysql84Row /\ fixture = AuroraMysql84PaddedPatchFixture
        /\ decisionError = "InvalidEngineVersion" THEN "aurora-mysql-84"
    ELSE IF first = AuroraMysql211BareRow /\ fixture = AuroraMysql211BareExtraPartFixture
        /\ decisionError = "InvalidEngineVersion" THEN "aurora-mysql-211-bare"
    ELSE IF first = AuroraMysql211PrefixedRow /\ fixture = AuroraMysql211PrefixedExtraPartFixture
        /\ decisionError = "InvalidEngineVersion" THEN "aurora-mysql-211-prefixed"
    ELSE IF first = AuroraMysql212BareHotfixRow /\ fixture = AuroraMysql212BareHotfixNeighborFixture
        /\ decisionError = "InvalidEngineVersion" THEN "aurora-mysql-212-bare"
    ELSE IF first = AuroraMysql212PrefixedHotfixRow /\ fixture = AuroraMysql212PrefixedHotfixNeighborFixture
        /\ decisionError = "InvalidEngineVersion" THEN "aurora-mysql-212-prefixed"
    ELSE IF first = CevCustomOracleRow /\ fixture = Fixture(CevConsecutivePeriodRow, "InvalidEngineVersion")
        /\ decisionError = "InvalidEngineVersion" THEN "custom-oracle-cev"
    ELSE IF first = CustomOracleReleaseRow /\ fixture \in CustomOracleReleaseRejections
        /\ decisionError = "InvalidEngineVersion" THEN
        LET path == CHOOSE entry \in CustomOracleReleasePaths : entry[1] = fixture IN path[2]
    ELSE IF first \in LegacyAuroraFirstRows /\ fixture = LegacyAuroraCaseFixture
        /\ decisionError = "InvalidEngineVersion" THEN "legacy-aurora-case"
    ELSE IF first = SqlServer61ByteTagRow /\ fixture = PostgresCalendarKeyOverCapFixture
        /\ decisionError = "InvalidEngineVersion" THEN "postgres-key-over-cap"
    ELSE "generic"
Init ==
    /\ phase = "first" /\ attempts = 0 /\ successes = 0
    /\ currentFixture = NoFixture /\ outcome = "none" /\ error = "none"
    /\ firstPublication = NoRow /\ PublicationCleared /\ recoveryCase = "generic" /\ consumerHistory = <<>>
Attempt(fixture, nextPhase) ==
    LET row == fixture.input
        decisionError == ErrorFor(row)
        accepted == decisionError = "none"
    IN
        /\ currentFixture' = fixture /\ error' = decisionError
        /\ outcome' = IF accepted THEN "accepted" ELSE "rejected"
        /\ published' = IF accepted THEN row ELSE NoRow
        /\ calendarTarget' = IF accepted THEN CalendarTarget(row) ELSE NoCalendarTarget
        /\ milestones' = IF ~accepted THEN NoMilestones
            ELSE IF row.kind = "StandardSupportEnd" THEN [NoMilestones EXCEPT !.standard = row.date.text]
            ELSE [NoMilestones EXCEPT !.extended = row.date.text]
        /\ consumerHistory' = IF accepted
            THEN Append(consumerHistory, CalendarTarget(row)) ELSE consumerHistory
        /\ firstPublication' = IF phase = "first" /\ accepted THEN row ELSE firstPublication
        /\ recoveryCase' = IF phase = "adverse"
            THEN RecoveryCaseFor(firstPublication, fixture, decisionError)
            ELSE recoveryCase
        /\ phase' = nextPhase /\ attempts' = attempts + 1
        /\ successes' = successes + (IF accepted THEN 1 ELSE 0)
FirstSuccessFrom(fixtures) ==
    /\ phase = "first"
    /\ \E fixture \in fixtures :
        Attempt(fixture, IF FirstPublicationCount(fixture.input) = 1 THEN "adverse" ELSE "repeat")
FirstSuccess == FirstSuccessFrom(SuccessfulFixtures)
RepeatedSuccess ==
    /\ phase = "repeat" /\ Attempt(currentFixture, "adverse")
AdverseAttemptFrom(fixtures) ==
    /\ phase = "adverse"
    /\ \E fixture \in fixtures : Attempt(fixture, "recover")
AdverseAttempt == AdverseAttemptFrom(RejectionFixtures)
RecoveryRow(first, recovery) ==
    IF recovery = "major-ambiguity" THEN PostgresAmbiguityRecoveryRow
    ELSE IF recovery = "postgres-r02" THEN PostgresRThreePartR3Row
    ELSE IF recovery = "aurora-mysql-84" THEN AuroraMysql84RecoveryRow
    ELSE IF recovery = "aurora-mysql-211-bare" THEN AuroraMysql211BareRecoveryRow
    ELSE IF recovery = "aurora-mysql-211-prefixed" THEN AuroraMysql211PrefixedRecoveryRow
    ELSE IF recovery = "aurora-mysql-212-bare" THEN AuroraMysql212BareRecoveryRow
    ELSE IF recovery = "aurora-mysql-212-prefixed" THEN AuroraMysql212PrefixedRecoveryRow
    ELSE IF recovery = "custom-oracle-cev" THEN CevCustomOracleRecoveryRow
    ELSE IF recovery \in CustomOracleReleaseRecoveryCases THEN CustomOracleReleaseRecoveryRow
    ELSE IF recovery = "legacy-aurora-case" THEN LegacyAuroraRecoveryRow
    ELSE IF recovery = "postgres-key-over-cap" THEN PostgresCalendarKeyAtCapRow
    ELSE IF first.engine = HappyRow.engine /\ first.parts = HappyRow.parts THEN PostgresDottedRow
    ELSE HappyRow
RecoveryAttempt ==
    /\ phase = "recover" /\ Attempt(Fixture(RecoveryRow(firstPublication, recoveryCase), "none"), "done")
Terminal == /\ phase = "done" /\ UNCHANGED vars
Next == FirstSuccess \/ RepeatedSuccess \/ AdverseAttempt \/ RecoveryAttempt \/ Terminal
KeyCapWitnessNext ==
    \/ FirstSuccessFrom({SqlServer61ByteTagFixture, Fixture(PostgresCalendarKeyAtCapRow, "none")})
    \/ RepeatedSuccess
    \/ AdverseAttemptFrom({PostgresCalendarKeyOverCapFixture})
    \/ RecoveryAttempt
    \/ Terminal
SqlServerUnrelatedRejectionWitnessNext ==
    \/ FirstSuccessFrom({SqlServer61ByteTagFixture})
    \/ RepeatedSuccess
    \/ AdverseAttemptFrom({PostgresRThreePartR02Fixture})
    \/ RecoveryAttempt
    \/ Terminal
AuroraMysql84BareHotfixWitnessNext ==
    \/ FirstSuccessFrom({Fixture(AuroraMysql84BareHotfixTwoRow, "none")})
    \/ RepeatedSuccess
    \/ AdverseAttemptFrom({AuroraMysql84BareHotfixNeighborFixture})
    \/ RecoveryAttempt
    \/ Terminal
LegacyReleaseWitnessNext ==
    \/ FirstSuccessFrom({Fixture(row, "none") : row \in LegacyAuroraFirstRows \cup {CustomOracleReleaseRow}})
    \/ RepeatedSuccess
    \/ /\ firstPublication \in LegacyAuroraFirstRows
       /\ AdverseAttemptFrom({LegacyAuroraCaseFixture})
    \/ /\ firstPublication = CustomOracleReleaseRow
       /\ AdverseAttemptFrom(CustomOracleReleaseRejections)
    \/ RecoveryAttempt
    \/ Terminal
Spec == Init /\ [][Next]_vars /\ WF_vars(Next)
Termination == <>(phase = "done")
RejectStepClearsPublication ==
    (phase = "adverse" /\ phase' = "recover") =>
        /\ outcome = "accepted" /\ published # NoRow
        /\ outcome' = "rejected" /\ PublicationCleared'
RejectionClearsPublication == [][RejectStepClearsPublication]_vars
HistoryAttemptDiscipline ==
    (attempts' = attempts + 1) =>
        IF outcome' = "accepted" THEN
            consumerHistory' = Append(consumerHistory, CalendarTarget(currentFixture'.input))
        ELSE
            /\ outcome' = "rejected"
            /\ consumerHistory' = consumerHistory
ConsumerHistoryTracksAttempts == [][HistoryAttemptDiscipline]_vars
RecoveryConsumerHistory ==
    (phase = "recover" /\ phase' = "done") =>
        /\ outcome = "rejected" /\ PublicationCleared
        /\ outcome' = "accepted" /\ published' # firstPublication
        /\ consumerHistory' = Append(consumerHistory, CalendarTarget(published'))
        /\ consumerHistory'[1] = CalendarTarget(firstPublication)
RecoveryAppendsDistinctConsumerPublication == [][RecoveryConsumerHistory]_vars

FixturePartTexts == PartTexts \cup {"02"}
FixtureTypes ==
    \A fixture \in Fixtures :
        /\ fixture.input.engine \in EngineTexts
        /\ Len(fixture.input.parts) \in 1..8
        /\ \A i \in 1..Len(fixture.input.parts) : fixture.input.parts[i] \in FixturePartTexts
        /\ fixture.input.kind \in KindTexts
        /\ fixture.input.date \in DateFixtures
        /\ fixture.input.source \in SrcFixtures \cup ReleaseFixtureSources
TypeOK ==
    /\ phase \in {"first", "repeat", "adverse", "recover", "done"}
    /\ attempts \in 0..4 /\ successes \in 0..3
    /\ recoveryCase \in {"generic", "major-ambiguity", "postgres-r02", "aurora-mysql-84",
        "aurora-mysql-211-bare", "aurora-mysql-211-prefixed", "aurora-mysql-212-bare",
        "aurora-mysql-212-prefixed", "custom-oracle-cev", "postgres-key-over-cap", "legacy-aurora-case"}
        \cup CustomOracleReleaseRecoveryCases
    /\ currentFixture \in Fixtures \cup {NoFixture}
    /\ outcome \in {"none", "accepted", "rejected"} /\ error \in Errors
    /\ published \in Rows \cup {NoRow} /\ firstPublication \in Rows \cup {NoRow}
    /\ milestones \in [standard : MilestoneValues, extended : MilestoneValues]
    /\ calendarTarget \in CalendarTargets \cup {NoCalendarTarget}
    /\ consumerHistory \in Seq(CalendarTargets) /\ Len(consumerHistory) \in 0..3
    /\ FixtureTypes
OutcomeMatchesInput ==
    IF currentFixture = NoFixture THEN /\ outcome = "none" /\ error = "none"
    ELSE /\ error = ErrorFor(currentFixture.input) /\ error = currentFixture.expectedError
         /\ outcome = IF currentFixture.expectedError = "none" THEN "accepted" ELSE "rejected"
NoStalePublication ==
    IF outcome = "accepted" THEN
        /\ published # NoRow /\ currentFixture # NoFixture
        /\ calendarTarget = CalendarTarget(currentFixture.input)
    ELSE IF outcome = "rejected" THEN
        /\ PublicationCleared /\ currentFixture # NoFixture /\ error # "none"
        /\ ErrorFor(currentFixture.input) # "none"
    ELSE PublicationCleared /\ currentFixture = NoFixture
NoStalePublicationAfterSuccess ==
    IF phase = "recover" /\ outcome = "rejected" THEN
        /\ currentFixture \in RejectionFixtures /\ firstPublication # NoRow
        /\ \E fixture \in SuccessfulFixtures : firstPublication = fixture.input
        /\ PublicationCleared /\ error # "none"
        /\ consumerHistory[1] = CalendarTarget(firstPublication)
        /\ Len(consumerHistory) = successes
    ELSE TRUE
AcceptedExactRetention ==
    IF outcome = "accepted" THEN
        /\ currentFixture # NoFixture /\ published = currentFixture.input
        /\ calendarTarget = CalendarTarget(published)
        /\ calendarTarget.engine = published.engine
        /\ calendarTarget.version = published.parts
        /\ calendarTarget.kind = published.kind
        /\ calendarTarget.date = published.date
        /\ calendarTarget.sourceId = published.source.id
        /\ IF published.kind = "StandardSupportEnd" THEN milestones.standard = published.date.text
           ELSE milestones.extended = published.date.text
    ELSE TRUE
AcceptedImpliesAdmitted ==
    IF outcome = "accepted" THEN
        /\ KeyAdmitted(published.engine, published.parts) /\ published.kind \in SupportedKinds
        /\ DateOk(published.date) /\ SourceOk(published.source)
    ELSE TRUE
PublishedKeyWellFormed ==
    IF published # NoRow THEN
        /\ \E fixture \in SuccessfulFixtures : published = fixture.input
        /\ KeyAdmitted(published.engine, published.parts)
    ELSE TRUE
StandardMilestone == milestones.standard
ExtendedMilestone == milestones.extended
SingleMilestoneBoundary ==
    IF published = NoRow THEN milestones = NoMilestones
    ELSE IF published.kind = "StandardSupportEnd" THEN
        StandardMilestone # "absent" /\ ExtendedMilestone = "absent"
    ELSE
        StandardMilestone = "absent" /\ ExtendedMilestone # "absent"
EngineIdLengthBoundary ==
    /\ Len(EngineBoundaryByteFixtures[EngineIdAtCap]) = MaxEngineIdBytes
    /\ Len(EngineBoundaryByteFixtures[EngineIdOverCap]) = MaxEngineIdBytes + 1
    /\ ErrorFor(EngineIdAtCapRow) = "none"
    /\ ErrorFor(EngineIdOverCapFixture.input) = "InvalidEngineId"
SourceLengthBoundary ==
    /\ ErrorFor(SourceNearCapRow) = "none" /\ ErrorFor(SourceAtCapRow) = "none"
    /\ ErrorFor(SourceMultibyteRow) = "none" /\ ErrorFor(OverCapSourceFixture.input) = "SourceIdTooLong"
    /\ ErrorFor(OverCapMultibyteFixture.input) = "SourceIdTooLong"
    /\ ErrorFor(MissingSourceFixture.input) = "MissingSourceId"
    /\ SourceNearCapRow.source.bytes = MaxSourceBytes - 1 /\ SourceAtCapRow.source.bytes = MaxSourceBytes
    /\ SourceMultibyteRow.source.bytes = MaxSourceBytes
    /\ SourceMultibyteRow.source.chars # SourceMultibyteRow.source.bytes
    /\ SourceOverCapMultibyteRow.source.bytes = MaxSourceBytes + 2
    /\ SourceOverCapMultibyteRow.source.chars <= MaxSourceBytes
    /\ OverCapSourceFixture.input.source.bytes = MaxSourceBytes + 1
PublicationIdentity == (phase \in {"repeat", "adverse"}) => published = firstPublication
ConsumerHistoryMatchesSuccesses ==
    /\ Len(consumerHistory) = successes
    /\ \A i \in 1..Len(consumerHistory) : consumerHistory[i] \in CalendarTargets
ConsumerHistoryRetainsFirstPublication ==
    IF firstPublication = NoRow THEN Len(consumerHistory) = 0
    ELSE IF Len(consumerHistory) = 0 THEN FALSE
    ELSE
        /\ consumerHistory[1] = CalendarTarget(firstPublication)
        /\ IF Len(consumerHistory) < FirstPublicationCount(firstPublication) THEN TRUE
           ELSE consumerHistory[FirstPublicationCount(firstPublication)] = CalendarTarget(firstPublication)
ConsumerHistoryPreservedOnRejection ==
    (phase = "recover" /\ outcome = "rejected") =>
        /\ Len(consumerHistory) = successes
        /\ consumerHistory[1] = CalendarTarget(firstPublication)
        /\ consumerHistory[Len(consumerHistory)] = CalendarTarget(firstPublication)
RepeatPreservesResult ==
    IF phase \in {"repeat", "adverse"} THEN
        /\ currentFixture.input = firstPublication /\ published = firstPublication
        /\ calendarTarget = CalendarTarget(firstPublication)
        /\ error = "none" /\ OutcomeMatchesInput
    ELSE TRUE
RecoveryRetainsAtCapKey ==
    (phase = "done" /\ recoveryCase = "postgres-key-over-cap") =>
        /\ firstPublication = SqlServer61ByteTagRow
        /\ published = PostgresCalendarKeyAtCapRow
        /\ KeyLen(published.parts) = MaxCalendarKeyBytes
        /\ ErrorFor(published) = "none"
        /\ consumerHistory[FirstPublicationCount(firstPublication) + 1] = CalendarTarget(published)
ConsumerReplayPreservesProjection ==
    IF phase \in {"repeat", "adverse"} THEN
        /\ attempts = successes
        /\ published = firstPublication
        /\ calendarTarget = CalendarTarget(firstPublication)
        /\ milestones = IF firstPublication.kind = "StandardSupportEnd"
            THEN [NoMilestones EXCEPT !.standard = firstPublication.date.text]
            ELSE [NoMilestones EXCEPT !.extended = firstPublication.date.text]
    ELSE TRUE
FixtureDecisionsMatchExpectations ==
    \A fixture \in Fixtures : ErrorFor(fixture.input) = fixture.expectedError
CommercialBoundaryTable ==
     /\ KeyAdmitted("oracle", <<"19", "0", "0", "0">>)
     /\ KeyAdmitted("custom-oracle", <<"19", "0", "0", "0">>)
     /\ KeyAdmitted("custom-oracle-ee", <<"19", "my_cev1">>)
     /\ KeyAdmitted("custom-oracle-ee-cdb", <<"19", "cdb_cev1">>)
     /\ KeyAdmitted("custom-oracle-ee", <<"19", "0", "0">>)
    /\ KeyAdmitted("sqlserver", <<"16", "00">>)
    /\ KeyAdmitted("custom-sqlserver-ee", <<"16", "00">>)
    /\ KeyAdmitted("db2", <<"11", "5">>)
    /\ KeyAdmitted("db2-ce", <<"11", "5", "9", "0">>)
    /\ KeyAdmitted("db2-ae", <<"11", "5", "9", "0", "sb00000000", "r1">>)
    /\ KeyErrorFor("oracle-ee", <<"19", "0", "0", "0", "ru-2024-04", "rur-2024-00", "r1">>) = "InvalidEngineVersion"
    /\ KeyErrorFor("oracle-ee", <<"19", "0", "0", "0", "ru-24-04", "rur-2024-04", "r1">>) = "InvalidEngineVersion"
    /\ KeyErrorFor("oracle-ee", <<"19", "0", "0", "0", "ru-2024-4", "rur-2024-04", "r1">>) = "InvalidEngineVersion"
    /\ KeyErrorFor("oracle-ee", <<"19", "0", "0", "0", "rur-2024-04", "ru-2024-04", "r1">>) = "InvalidEngineVersion"
    /\ KeyErrorFor("oracle-ee", <<"19", "0", "0", "0", "ru-2024-04", "rur-2024-04", "r">>) = "InvalidEngineVersion"
    /\ KeyErrorFor("oracle-ee", <<"19", "0", "0", "0", "extra", "rur-2024-04", "r1">>) = "InvalidEngineVersion"
    /\ KeyErrorFor("oracle-ee", <<"19", "0", "0", "0", "v1", "2">>) = "InvalidEngineVersion"
    /\ KeyErrorFor("sqlserver-se", <<"016", "00">>) = "InvalidEngineVersion"
    /\ KeyErrorFor("sqlserver-se", <<"16", "00", "4095">>) = "InvalidEngineVersion"
    /\ KeyErrorFor("db2-se", <<"11", "5", "9", "0", "v1">>) = "InvalidEngineVersion"
    /\ KeyErrorFor("db2-se", <<"11", "5", "9", "0", "sb00000000", "r">>) = "InvalidEngineVersion"
    /\ KeyErrorFor("sqlserver-se", <<"11", "5", "9", "0", "sb00000000", "r1">>) = "InvalidEngineVersion"
    /\ KeyErrorFor("oracle-ee-extra", <<"19", "0", "0", "0">>) = "InvalidEngineVersion"
    /\ KeyErrorFor("sqlserver-ee-extra", <<"16", "00">>) = "InvalidEngineVersion"
    /\ KeyErrorFor("db2-se-extra", <<"11", "5">>) = "AmbiguousEngineVersion"
    /\ KeyAdmitted("oracle-ee-extra", <<"1", "2", "3">>)
CustomOracleReleaseGrammar ==
    LET release == CustomOracleReleaseRow.parts
        recovery == CustomOracleReleaseRecoveryRow.parts
        mrp == [release EXCEPT ![6] = "mrp-2024-05"]
        shortCev == <<"19", "0", "0", "ru-2024-04">>
        teamCev == <<"19", "0", "0", "0", "team_cev", "rc1">>
        malformedTails == {fixture.input.parts : fixture \in CustomOracleReleaseRejections}
            \cup {Append(teamCev, tag) : tag \in {"mrp-2024-05", "spb-1"}}
            \cup {[release EXCEPT ![5] = tag, ![6] = "ru-2024-04"] : tag \in {"spb-1", "mrp-2024-05"}}
            \cup {[release EXCEPT ![2] = "00"], [release EXCEPT ![5] = "ru-"],
                  [release EXCEPT ![5] = "ru-24-04"], [release EXCEPT ![6] = "rur-2024-00"],
                  [release EXCEPT ![6] = "spb-0"], [release EXCEPT ![7] = "r02"],
                  SubSeq(release, 1, 5), SubSeq(release, 1, 6), Append(release, "extra"),
                  [OracleMrpRow.parts EXCEPT ![6] = "mrp-2026-09"]}
    IN /\ OracleForm(release) /\ OracleRuTailReserved(release)
       /\ OracleForm(recovery) /\ OracleRuTailReserved(recovery)
       /\ OracleForm(mrp) /\ OracleRuTailReserved(mrp)
       /\ CevVersionForm(shortCev) /\ ~OracleRuTailReserved(shortCev) /\ ~OracleForm(shortCev)
       /\ CevVersionForm(teamCev) /\ ~OracleRuTailReserved(teamCev) /\ ~OracleForm(teamCev)
       /\ \A parts \in malformedTails :
            CevVersionForm(parts) /\ OracleRuTailReserved(parts) /\ ~OracleForm(parts)
       /\ \A engine \in CustomOracleEngines :
            /\ KeyAdmitted(engine, release) /\ KeyAdmitted(engine, recovery)
            /\ KeyAdmitted(engine, mrp) /\ KeyAdmitted(engine, shortCev)
            /\ KeyAdmitted(engine, teamCev)
            /\ \A parts \in malformedTails : KeyErrorFor(engine, parts) = "InvalidEngineVersion"
CevGrammar ==
    /\ CustomOracleReleaseGrammar
    /\ KeyAdmitted("custom-oracle", <<"19", "my_cev1">>)
    /\ KeyAdmitted("custom-oracle-ee", <<"19", "my_cev1">>)
    /\ KeyAdmitted("custom-oracle-ee-cdb", <<"19", "cdb_cev1">>)
    /\ KeyAdmitted("custom-oracle-se2", <<"19", "cdb_cev1">>)
    /\ KeyAdmitted("custom-oracle-se2-cdb", <<"19", "cdb_cev1">>)
    /\ KeyAdmitted("custom-oracle-ee", <<"19", "0", "0">>)
    /\ KeyAdmitted("custom-oracle-ee", <<"19", CevAtCapSuffix>>)
    /\ KeyErrorFor("custom-oracle-ee", <<"19", "", "cdb_cev1">>) = "InvalidEngineVersion"
    /\ KeyErrorFor("custom-oracle-ee", <<"19", "">>) = "InvalidEngineVersion"
    /\ KeyErrorFor("custom-oracle-ee", <<"19", "my_cev1", "">>) = "InvalidEngineVersion"
    /\ KeyErrorFor("custom-oracle-ee", <<"19", "My_cev1">>) = "InvalidEngineVersion"
    /\ KeyErrorFor("custom-oracle-ee", <<"19", CevOverCapSuffix>>) = "InvalidEngineVersion"
    /\ KeyAdmitted("custom-oracle-ee", <<"19", "ru-2024-04", "rur-2024-04", "r1">>)
    /\ ~KeyAdmitted("oracle-ee", <<"19", "my_cev1">>)
    /\ ErrorFor(CevAtCapOracleRow) = "none"
    /\ CalendarTarget(CevCustomOracleRow) =
        [engine |-> "custom-oracle-ee", version |-> <<"19", "my_cev1">>,
         kind |-> "ExtendedSupportEnd", date |-> D20310405, sourceId |-> SrcSmall.id]
    /\ CalendarTarget(CevCustomOracleRow) # CalendarTarget(CevCustomOracleRecoveryRow)
    /\ KeyLen(CevAtCapOracleRow.parts) = 50
    /\ LET nearCap == <<"19", SubSeq(CevAtCapSuffix, 1, 46)>>
           adjacentOverCap == <<"19", CevAtCapSuffix \o "a">>
       IN /\ KeyLen(nearCap) = 49 /\ KeyAdmitted("custom-oracle-ee", nearCap)
          /\ KeyLen(adjacentOverCap) = 51
          /\ KeyErrorFor("custom-oracle-ee", adjacentOverCap) = "InvalidEngineVersion"
    /\ Len(CevOverCapSuffix) = 51
    /\ KeyLen(CevOverCapRow.parts) = 54
    /\ KeyLen(CustomSqlServerCevAtCapRow.parts) = 50
    /\ KeyLen(CustomSqlServerCevOverCapFixture.input.parts) = 51
    /\ KeyLen(SqlServerBoundaryRow("sqlserver-ee", SqlServerVTagAtCevCapSuffix).parts) = 50
    /\ KeyLen(SqlServerBoundaryRow("sqlserver-ee", SqlServerVTagOverCevCapSuffix).parts) = 51
    /\ LET multipartAtCap == Append(CustomSqlServerCev16Row.parts, SubSeq(SqlServerCevBoundaryDigits, 1, 29))
           multipartOverCap == Append(CustomSqlServerCev16Row.parts, SqlServerCevBoundaryDigits)
       IN /\ KeyLen(multipartAtCap) = 50 /\ KeyLen(multipartOverCap) = 51
          /\ \A engine \in CustomSqlServerEngines :
               /\ KeyAdmitted(engine, multipartAtCap)
               /\ \A parts \in {CustomSqlServerCevOverCapFixture.input.parts, multipartOverCap,
                    SqlServerBoundaryRow(engine, SqlServerVTagOverCevCapSuffix).parts} :
                      KeyErrorFor(engine, parts) = "InvalidEngineVersion"
    /\ \A engine \in CustomSqlServerEngines \cup DeveloperSqlServerEngines :
        /\ KeyAdmitted(engine, <<"16", "00", "4215", "2">>)
        /\ KeyAdmitted(engine, CustomSqlServerCev16Row.parts)
        /\ KeyAdmitted(engine, CustomSqlServerCevMultipartRow.parts)
        /\ KeyAdmitted(engine, CustomSqlServerCevAtCapRow.parts)
        /\ \A parts \in {CustomSqlServerCevEmptySegmentFixture.input.parts,
                       <<"16", "00", "4215", "two", "my_cev1">>,
                       <<"16", "00", "4215", "2", "">>,
                       <<"16", "00", "4215", "2", "", "my_cev1">>,
                       <<"16", "00", "4215", "2", "my_cev1", "">>,
                       <<"16", "00", "4215", "2", "My_cev1">>,
                       <<"16", "00", "4215", "2", "my+cev1">>} :
              KeyErrorFor(engine, parts) = "InvalidEngineVersion"
    /\ \A engine \in DeveloperSqlServerEngines :
        /\ KeyAdmitted(engine, SqlServerDevSeCevRow.parts)
        /\ \A total \in 51..60 :
            LET suffix == SubSeq(SqlServerDeveloperCevAtCapSuffix, 1, total - 13)
                parts == [SqlServerDevSeCevRow.parts EXCEPT ![5] = suffix]
            IN KeyLen(parts) = total /\ KeyAdmitted(engine, parts)
        /\ LET overCap == SqlServerDeveloperCevOverCapFixture(engine).input.parts
           IN KeyLen(overCap) = 61 /\ KeyErrorFor(engine, overCap) = "InvalidEngineVersion"
        /\ LET tail == SubSeq(SqlServerDeveloperCevAtCapSuffix, 1, 42)
               atSuffixCap == <<"1", "0", "0", "0", "my_cev1", tail>>
               overSuffixCap == [atSuffixCap EXCEPT ![6] = tail \o "v"]
           IN /\ KeyLen(atSuffixCap) = 58 /\ KeyAdmitted(engine, atSuffixCap)
              /\ KeyLen(overSuffixCap) = 59 /\ KeyErrorFor(engine, overSuffixCap) = "InvalidEngineVersion"
    /\ LET nearSuffixCap == SqlServerVTagOverDeveloperCevCapSuffix \o "7"
           atSuffixCap == nearSuffixCap \o "8"
           overSuffixCap == SqlServerVTagOverDeveloperCevCapSuffix \o "789"
       IN /\ Len(nearSuffixCap) = MaxSqlServerCevSuffixBytes - 1
          /\ Len(atSuffixCap) = MaxSqlServerCevSuffixBytes
          /\ Len(overSuffixCap) = MaxSqlServerCevSuffixBytes + 1
          /\ \A engine \in StandardSqlServerEngines \cup DeveloperSqlServerEngines :
               /\ KeyAdmitted(engine, <<"16", "00", "4215", "2", "v03">>)
               /\ \A suffix \in SqlServerTagBoundarySuffixes \cup {SqlServerVTagOverDeveloperCevCapSuffix,
                      nearSuffixCap, atSuffixCap, overSuffixCap} :
                     KeyAdmitted(engine, SqlServerBoundaryRow(engine, suffix).parts)
    /\ KeyLen(SqlServer61ByteTagRow.parts) = 61
    /\ ErrorFor(SqlServer61ByteTagRow) = "none"
    /\ \A engine \in StandardSqlServerEngines :
        /\ KeyErrorFor(engine, CustomSqlServerCev16Row.parts) = "InvalidEngineVersion"
        /\ KeyErrorFor(engine, CustomSqlServerCevMultipartRow.parts) = "InvalidEngineVersion"
        /\ KeyErrorFor(engine, SqlServerDevSeCevRow.parts) = "InvalidEngineVersion"
    /\ CalendarTarget(CustomSqlServerCev15Row) =
        [engine |-> "custom-sqlserver-ee", version |-> <<"15", "00", "4249", "2", "my_cevtest">>,
         kind |-> "ExtendedSupportEnd", date |-> D20311005, sourceId |-> SrcSmall.id]
    /\ CalendarTarget(CustomSqlServerCev16Row) =
        [engine |-> "custom-sqlserver-ee", version |-> <<"16", "00", "4215", "2", "my_cev1">>,
         kind |-> "StandardSupportEnd", date |-> D20310405, sourceId |-> SrcSmall.id]
LegacyAuroraGrammar ==
    /\ ErrorFor(LegacyAuroraRow) = "none" /\ KeyLen(LegacyAuroraRow.parts) = 7
    /\ KeyAdmitted("aurora", <<"5", "6", "10">>)
    /\ ErrorFor(LegacyAuroraConsumerRow) = "none" /\ ErrorFor(LegacyAuroraRecoveryRow) = "none"
    /\ KeyErrorFor("aurora", <<"5", "6">>) = "AmbiguousEngineVersion"
    /\ \A parts \in {LegacyAuroraCaseFixture.input.parts, <<"5", "6", "10b">>,
                     <<"5", "6", "11a">>, <<"05", "6", "10a">>, Append(LegacyAuroraParts, "1")} :
         KeyErrorFor("aurora", parts) = "InvalidEngineVersion"
    /\ \A engine \in {"aurora-mysql", "mysql", "testdb"} :
         KeyErrorFor(engine, LegacyAuroraParts) = "InvalidEngineVersion"
GrammarBoundaryTable ==
    /\ CommercialBoundaryTable
    /\ LegacyAuroraGrammar
    /\ \A p \in PartTexts : IsDecimalMajor(p) => OracleMajorForm(<<p>>)
    /\ ~OracleMajorForm(<<"019">>)
    /\ OracleMajorForm(<<"20240208">>)
    /\ KeyAdmitted("oracle-ee", <<"19">>)
    /\ KeyAdmitted("oracle-ee", <<"21">>)
    /\ KeyAdmitted("oracle-ee", <<"12345678901234567890">>)
    /\ KeyAdmitted("oracle-ee", <<"19", "0", "0", "0">>)
    /\ KeyErrorFor("oracle-ee", <<"019">>) = "InvalidEngineVersion"
    /\ ErrorFor(OracleMajorRow) = "none"
    /\ ErrorFor(OracleMajor21Row) = "none"
    /\ ErrorFor(OracleMajorLeadingZeroFixture.input) = "InvalidEngineVersion"
    /\ ErrorFor(OracleDottedRow) = "none"
    /\ CalendarTarget(OracleMajorRow) =
        [engine |-> "oracle-ee", version |-> <<"19">>, kind |-> "ExtendedSupportEnd",
         date |-> D20310405, sourceId |-> SrcSmall.id]
    /\ CalendarTarget(OracleMajor21Row) =
        [engine |-> "oracle-ee", version |-> <<"21">>, kind |-> "ExtendedSupportEnd",
         date |-> D20311005, sourceId |-> SrcSmall.id]
    /\ CalendarTarget(OracleMajor21Row) # CalendarTarget(OracleMajorRow)
    /\ CalendarTarget(OracleDottedRow) =
        [engine |-> "oracle-ee", version |-> <<"19", "0", "0", "0">>, kind |-> "ExtendedSupportEnd",
         date |-> D20310405, sourceId |-> SrcSmall.id]
    /\ CalendarTarget(OracleMajorRow) # CalendarTarget(OracleDottedRow)
    /\ CalendarTarget(OracleMajorRow) # CalendarTarget(OracleMajor21Row)
    /\ ~FixtureEngineAdmitted("postgress")
    /\ VersionErrorFor("postgress", <<"8", "x">>) = "AmbiguousEngineVersion"
    /\ KeyErrorFor("postgress", <<"8", "x">>) = "InvalidEngineId"
    /\ ErrorFor(PostgressAmbiguousFixture.input) = "InvalidEngineId"
    /\ KeyErrorFor("aurora-mysql", <<"3", "00", "0">>) = "InvalidEngineVersion"
    /\ KeyAdmitted("postgres", <<"17">>)
    /\ KeyAdmitted("postgres", <<"17", "2">>)
    /\ KeyAdmitted("postgres", <<"17", "2", "0">>)
    /\ KeyAdmitted("postgres", <<"13", "23-rds", "20260819">>)
    /\ KeyAdmitted("postgres", <<"17", "2", "23-rds", "20260819">>)
    /\ KeyAdmitted("postgres", <<"18", "4-R2">>)
    /\ KeyAdmitted("postgres", <<"18", "4-R10">>)
    /\ ~KeyAdmitted("postgres", <<"18", "4-r2">>)
    /\ ~KeyAdmitted("postgres", <<"18", "4-R">>)
    /\ ~KeyAdmitted("postgres", <<"18", "4-Rx">>)
    /\ ~KeyAdmitted("postgres", <<"18", "04-R2">>)
    /\ ~KeyAdmitted("postgres", <<"18", "4-R2x">>)
    /\ ~KeyAdmitted("postgres", <<"18", "4-R2", "0">>)
    /\ ~KeyAdmitted("postgres", <<"18", "4-R0">>)
    /\ ~KeyAdmitted("postgres", <<"18", "4-R02">>)
    /\ KeyAdmitted("aurora-postgresql", <<"13">>)
    /\ KeyAdmitted("aurora-postgresql", <<"17">>)
    /\ KeyAdmitted("aurora-postgresql", <<"17", "2">>)
    /\ KeyAdmitted("aurora-postgresql", <<"16", "11">>)
    /\ KeyAdmitted("aurora-postgresql", <<"16", "11-limitless">>)
    /\ ~KeyAdmitted("aurora-postgresql", <<"16", "11-Limitless">>)
    /\ ~KeyAdmitted("aurora-postgresql", <<"16", "11-limitless-extra">>)
    /\ ~KeyAdmitted("aurora-postgresql", <<"16", "11", "2-limitless">>)
    /\ KeyAdmitted("mysql", <<"8", "4">>) /\ KeyAdmitted("mysql", <<"8", "4", "0">>)
    /\ KeyAdmitted("mysql", <<"8", "0", "46-RDS", "20260624">>)
    /\ KeyAdmitted("mysql", <<"8", "0", "46-RDS", "20261202">>)
    /\ KeyAdmitted("mysql", <<"8", "4", "13", "R5">>)
    /\ KeyAdmitted("mysql", <<"5", "7", "44-RDS", "20240208", "R2">>)
    /\ ErrorFor(AuroraPostgresMajorRow) = "none"
    /\ AuroraPostgresMajorRow.engine = "aurora-postgresql"
    /\ AuroraPostgresMajorRow.parts = <<"13">>
    /\ AuroraPostgresMajorRow.kind = "StandardSupportEnd"
    /\ AuroraPostgresMajorRow.date = D20260228
    /\ ErrorFor(AuroraMysqlBarePatchRow) = "none"
    /\ AuroraMysqlBarePatchRow.parts = <<"3", "04", "0">>
    /\ AuroraMysqlBarePatchRow.kind = "StandardSupportEnd"
    /\ AuroraMysqlBarePatchRow.date = D20310405
    /\ KeyAdmitted("aurora-mysql", <<"8", "0", "mysql_aurora", "3", "04", "0">>)
    /\ ~KeyAdmitted("aurora-mysql", <<"8", "0", "mysql_aurora", "3", "004", "0">>)
    /\ MysqlR5Row.parts = <<"8", "4", "13", "R5">>
    /\ MysqlR5Row.engine = "mysql"
    /\ MysqlR5Row.kind = "StandardSupportEnd"
    /\ MysqlR5Row.date = D20310405
    /\ MysqlRdsR2Row.parts = <<"5", "7", "44-RDS", "20240208", "R2">>
    /\ MysqlRdsR2Row.engine = "mysql"
    /\ MysqlRdsR2Row.kind = "ExtendedSupportEnd"
    /\ MysqlRdsR2Row.date = D20311005
    /\ ~KeyAdmitted("mysql", <<"8", "4", "13", "r5">>)
    /\ ~KeyAdmitted("mysql", <<"5", "7", "44-RDS", "20240208", "r2">>)
    /\ ~KeyAdmitted("mysql", <<"8", "4", "13", "R5", "extra">>)
    /\ ~KeyAdmitted("mysql", <<"5", "7", "44-RDS", "20240208", "R2", "extra">>)
    /\ ~KeyAdmitted("aurora-mysql", <<"3", "004", "0">>)
    /\ KeyAdmitted("aurora-mysql", <<"3", "04">>)
    /\ KeyAdmitted("aurora-mysql", <<"3", "04", "0">>)
    /\ ~KeyAdmitted("aurora-mysql", <<"3", "004", "0">>)
    /\ ~KeyAdmitted("aurora-mysql", <<"8", "0", "mysql_aurora", "3", "04">>)
    /\ KeyAdmitted("aurora-mysql", <<"8", "0", "mysql_aurora", "3", "04", "0">>)
    /\ KeyAdmitted("aurora-mysql", <<"8", "0", "mysql_aurora", "3", "0", "4">>)
    /\ ~KeyAdmitted("aurora-mysql", <<"8", "0", "mysql_aurora", "3", "0", "4", "0">>)
    /\ KeyAdmitted("mariadb", <<"10", "6">>) /\ KeyAdmitted("mariadb", <<"10", "6", "28">>)
    /\ KeyAdmitted("testdb", <<"1", "2", "3">>)
    /\ KeyAdmitted("postgres", <<"13", "23-RDS", "20260819">>)
    /\ KeyAdmitted("postgres", <<"13", "23-rds", "20260819">>)
    /\ KeyAdmitted("postgres", <<"13", "23-rds", "20260819", "R2">>)
    /\ ~KeyAdmitted("postgres", <<"13", "23-rds", "20261319">>)
    /\ KeyAdmitted("postgres", <<"13", "23-rds", "20240229">>)
    /\ ~KeyAdmitted("postgres", <<"13", "23-rds", "20000230">>)
    /\ ~KeyAdmitted("postgres", <<"13", "23-rds", "20260229">>)
    /\ KeyErrorFor("postgres", <<"13", "23-rds">>) = "InvalidEngineVersion"
    /\ KeyErrorFor("postgres", <<"13", "23-rds", "2026081">>) = "InvalidEngineVersion"
    /\ KeyErrorFor("postgres", <<"17", "2", "3", "4">>) = "InvalidEngineVersion"
    /\ KeyErrorFor("postgres", <<"17", "x">>) = "AmbiguousEngineVersion"
    /\ KeyErrorFor("aurora-postgresql", <<"17", "x">>) = "AmbiguousEngineVersion"
    /\ KeyErrorFor("mysql", <<"8">>) = "InvalidEngineVersion"
    /\ KeyErrorFor("mysql", <<"8", "*">>) = "AmbiguousEngineVersion"
    /\ KeyErrorFor("mysql", <<"8", "0", "46-RDS">>) = "InvalidEngineVersion"
    /\ KeyErrorFor("mysql", <<"8", "0", "46-RDS", "2026081">>) = "InvalidEngineVersion"
    /\ KeyErrorFor("mysql", <<"8", "0", "46-RDS", "202612020">>) = "InvalidEngineVersion"
    /\ KeyErrorFor("mysql", <<"8", "0", "46-RDS", "20260230">>) = "InvalidEngineVersion"
    /\ KeyErrorFor("mysql", <<"8", "0", "46-RDS", "20261202", "0">>) = "InvalidEngineVersion"
    /\ KeyErrorFor("mysql", <<"8", "0", "46-rds", "20261202">>) = "InvalidEngineVersion"
    /\ KeyErrorFor("mariadb", <<"10">>) = "InvalidEngineVersion"
    /\ KeyErrorFor("mariadb", <<"10", "6", "28", "1">>) = "InvalidEngineVersion"
    /\ KeyErrorFor("testdb", <<"1", "2">>) = "AmbiguousEngineVersion"
    /\ KeyErrorFor("testdb", <<"1">>) = "InvalidEngineVersion"
    /\ KeyErrorFor("MySQL", <<"17">>) = "InvalidEngineId"
    /\ VersionErrorFor("MySQL", UppercaseEngineFixture.input.parts) = "none"
    /\ ErrorFor(UppercaseEngineFixture.input) = "InvalidEngineId"
    /\ KeyErrorFor("mysql-", <<"8", "4">>) = "InvalidEngineId"
    /\ KeyErrorFor("", <<"17">>) = "InvalidEngineId"
    /\ IsDecimalMajor(BigNum) /\ IsDecimalMajor(HugeNum)
    /\ KeyLen(KeyNearCapRow.parts) = 253 /\ ErrorFor(KeyNearCapRow) = "none"
    /\ KeyLen(KeyOverCapFixture.input.parts) > MaxCalendarKeyBytes
    /\ ErrorFor(KeyOverCapFixture.input) = "InvalidEngineVersion"
    /\ KeyLen(PostgresCalendarKeyNearCapRow.parts) = MaxCalendarKeyBytes - 1
    /\ ErrorFor(PostgresCalendarKeyNearCapRow) = "none"
    /\ KeyLen(PostgresCalendarKeyAtCapRow.parts) = MaxCalendarKeyBytes
    /\ ErrorFor(PostgresCalendarKeyAtCapRow) = "none"
    /\ KeyLen(PostgresCalendarKeyOverCapRow.parts) = MaxCalendarKeyBytes + 1
    /\ PostgresVersionError(PostgresCalendarKeyOverCapRow.parts) = "none"
    /\ ErrorFor(PostgresCalendarKeyOverCapFixture.input) = "InvalidEngineVersion"
    /\ KeyLen(AmbiguousAtCapFixture.input.parts) = MaxCalendarKeyBytes
    /\ ErrorFor(AmbiguousAtCapFixture.input) = "AmbiguousEngineVersion"
    /\ KeyLen(KeyOverCapAmbiguousFixture.input.parts) > MaxCalendarKeyBytes
    /\ ErrorFor(KeyOverCapAmbiguousFixture.input) = "InvalidEngineVersion"

GrammarOracleHasTeeth ==
    /\ ErrorFor(HappyRow) = "none"
    /\ MajorOnlyRejectingError(HappyRow) = "InvalidEngineVersion"
    /\ ErrorFor(AuroraPostgresMajorRow) = "none"
    /\ AuroraMajorRejectingError(AuroraPostgresMajorRow) = "InvalidEngineVersion"
    /\ ErrorFor(MysqlRds20260624Row) = "none"
    /\ ErrorFor(MysqlRds20261202Row) = "none"
    /\ ErrorFor(MysqlR5Row) = "none"
    /\ ErrorFor(MysqlRdsR2Row) = "none"
    /\ ErrorFor(AuroraMysqlMinorRow) = "none"
    /\ ErrorFor(AuroraMysqlBarePatchRow) = "none"
    /\ ErrorFor(AuroraPostgresLimitlessRow) = "none"
    /\ DateOk(AuroraPostgresLimitlessRow.date)
    /\ AuroraPostgresLimitlessRow.date = D20260228
    /\ AuroraPostgresLimitlessRow.engine = "aurora-postgresql"
    /\ AuroraPostgresLimitlessRow.parts = <<"16", "11-limitless">>
    /\ AuroraPostgresLimitlessRow.kind = "StandardSupportEnd"
    /\ ErrorFor(OnePartMariadbFixture.input) = "InvalidEngineVersion"
    /\ LooseTrackError(OnePartMariadbFixture.input) = "none"
    /\ ErrorFor(MajorAmbiguousFixture.input) = "AmbiguousEngineVersion"
    /\ NoAmbiguityError(MajorAmbiguousFixture.input) = "InvalidEngineVersion"
    /\ ErrorFor(MysqlRdsNoStampFixture.input) = "InvalidEngineVersion"
    /\ MysqlRdsWithoutStampError(MysqlRdsNoStampFixture.input.parts) = "none"
    /\ ErrorFor(SourceMultibyteRow) = "none"
    /\ ErrorFor(SourceOverCapMultibyteRow) = "SourceIdTooLong"
    /\ CharCapError(SourceOverCapMultibyteRow) = "none"
    /\ MergedVersion(MysqlPatchRow) # MysqlPatchRow.parts
    /\ StampIgnoringLength(EdgeRow.parts) < KeyLen(EdgeRow.parts)
    /\ MysqlRds20260624Row.parts # MysqlRds20261202Row.parts
    /\ MysqlRds20260624Row.date # MysqlRds20261202Row.date
    /\ MysqlRdsStampIgnoringDate(MysqlRds20261202Row) # MysqlRds20261202Row.date

PostgresRdsGrammar ==
    /\ KeyAdmitted("postgres", <<"11", "22-RDS", "20240208">>)
    /\ KeyAdmitted("postgres", <<"11", "44-RDS", "20240208", "R4">>)
    /\ KeyAdmitted("postgres", <<"11", "47-rds", "20240208">>)
    /\ ~KeyAdmitted("postgres", <<"11", "047-RDS", "20240208">>)
    /\ ~KeyAdmitted("postgres", <<"11", "47-Rds", "20240208">>)
    /\ KeyAdmitted("postgres", <<"11", "22-RDS", "20240208", "R2">>)
    /\ KeyAdmitted("postgres", <<"11", "22-rds", "20240208", "R2">>)
    /\ KeyAdmitted("postgres", <<"13", "23-RDS", "20260819">>)
    /\ KeyAdmitted("postgres", <<"13", "23-rds", "20260819">>)
    /\ KeyAdmitted("postgres", <<"13", "23-rds", "20260819", "R2">>)
    /\ ~KeyAdmitted("postgres", <<"13", "23-rds", "20261319", "R2">>)
    /\ KeyAdmitted("postgres", <<"13", "23-rds", "20240229", "R2">>)
    /\ ~KeyAdmitted("postgres", <<"11", "22-RDS", "20261319">>)
    /\ ~KeyAdmitted("postgres", <<"11", "22-RDS", "20260230">>)
    /\ ~KeyAdmitted("postgres", <<"11", "22-RDS", "21000229">>)
    /\ KeyAdmitted("postgres", <<"11", "22-RDS", "20240229", "R2">>)
    /\ ~KeyAdmitted("postgres", <<"11", "22-RDS", "00000208">>)
    /\ ~KeyAdmitted("postgres", <<"11", "22-RDS", "20240208", "R0">>)
    /\ ~KeyAdmitted("postgres", <<"11", "22-RDS", "20240208", "R02">>)
    /\ KeyAdmitted("postgres", <<"11", "22-RDS", "20000229">>)
    /\ KeyAdmitted("postgres", <<"11", "22-RDS", "20240229">>)
    /\ ~KeyAdmitted("postgres", <<"11", "22-RDS", "20260229">>)
    /\ ErrorFor(PostgresRdsPatchRow) = "none"
    /\ CalendarTarget(PostgresRdsPatchRow) =
        [engine |-> "postgres", version |-> <<"11", "22-RDS", "20240208", "R2">>,
         kind |-> "ExtendedSupportEnd", date |-> D20311005, sourceId |-> SrcSmall.id]
    /\ CalendarTarget(PostgresRdsPatchRow) # CalendarTarget(EdgeRow)
    /\ ErrorFor(PostgresRdsInvalidMonthFixture.input) = "InvalidEngineVersion"
    /\ ErrorFor(PostgresRdsInvalidDayFixture.input) = "InvalidEngineVersion"
    /\ ErrorFor(PostgresRdsZeroRevisionFixture.input) = "InvalidEngineVersion"
    /\ ErrorFor(PostgresRdsLeadingZeroRevisionFixture.input) = "InvalidEngineVersion"

OracleSuffixGrammar ==
    /\ ErrorFor(OracleRurR2Row) = "none"
    /\ KeyAdmitted("oracle-ee", <<"19", "0", "0", "0", "ru-2024-04", "rur-2024-04", "r2">>)
    /\ CalendarTarget(OracleRurR2Row) =
        [engine |-> "oracle-ee", version |-> <<"19", "0", "0", "0", "ru-2024-04", "rur-2024-04", "r2">>,
         kind |-> "ExtendedSupportEnd", date |-> D20311005, sourceId |-> SrcSmall.id]
    /\ CalendarTarget(OracleRurR2Row) # CalendarTarget(OracleRurR1Row)
    /\ ErrorFor(OracleRurPaddedRevisionFixture.input) = "InvalidEngineVersion"
    /\ ~KeyAdmitted("oracle-ee", <<"19", "0", "0", "0", "ru-2024-04", "rur-2024-04", "r0">>)
    /\ ErrorFor(OracleMrpSameMonthRow) = "none"
    /\ CalendarTarget(OracleMrpSameMonthRow) =
        [engine |-> "oracle-ee", version |-> <<"19", "0", "0", "0", "ru-2026-10", "mrp-2026-10", "r1">>,
         kind |-> "ExtendedSupportEnd", date |-> D20311005, sourceId |-> SrcSmall.id]
    /\ ErrorFor(OracleMrpPreviousMonthFixture.input) = "InvalidEngineVersion"
    /\ KeyAdmitted("oracle-ee", <<"19", "0", "0", "0", "ru-2026-10", "mrp-2026-11", "r1">>)
    /\ KeyAdmitted("oracle-ee", <<"19", "0", "0", "0", "ru-2026-10", "mrp-2027-01", "r1">>)
    /\ ErrorFor(OracleMrpBeforeRuFixture.input) = "InvalidEngineVersion"
    /\ KeyAdmitted("oracle-ee", <<"19", "0", "0", "0", "ru-2026-10", "rur-2026-10", "r1">>)
    /\ KeyAdmitted("oracle-ee", <<"19", "0", "0", "0", "ru-2026-10", "spb-1", "r1">>)
    /\ ~KeyAdmitted("oracle-ee", <<"19", "0", "0", "0", "ru-2026-10", "spb-0", "r1">>)
    /\ ~KeyAdmitted("oracle-ee", <<"19", "0", "0", "0", "ru-2026-10", "spb-01", "r1">>)
    /\ KeyAdmitted("oracle-ee", <<"19", "0", "0", "0", "ru-2026-10", "spb-123", "r1">>)
    /\ ~KeyAdmitted("oracle-ee", <<"19", "0", "0", "0", "ru-2026-13", "mrp-2026-11", "r1">>)
    /\ ~KeyAdmitted("oracle-ee", <<"19", "0", "0", "0", "ru-2026-10", "mrp-2026-13", "r1">>)
    /\ ErrorFor(OracleMrpRow) = "none"
    /\ ErrorFor(OracleSpbRow) = "none"
    /\ CalendarTarget(OracleMrpRow) =
        [engine |-> "oracle-ee", version |-> <<"19", "0", "0", "0", "ru-2026-10", "mrp-2026-11", "r1">>,
         kind |-> "ExtendedSupportEnd", date |-> D20311005, sourceId |-> SrcSmall.id]
    /\ CalendarTarget(OracleSpbRow) =
        [engine |-> "oracle-ee", version |-> <<"19", "0", "0", "0", "ru-2026-10", "spb-1", "r1">>,
         kind |-> "ExtendedSupportEnd", date |-> D20320229, sourceId |-> SrcSmall.id]
    /\ ErrorFor(OracleMrpInvalidMonthFixture.input) = "InvalidEngineVersion"
    /\ ErrorFor(OracleSpbZeroRevisionFixture.input) = "InvalidEngineVersion"
EngineSuffixGrammar == PostgresRdsGrammar /\ OracleSuffixGrammar
MysqlRdsStampGrammar ==
    /\ KeyAdmitted("mysql", <<"8", "0", "46-RDS", "20260624">>)
    /\ KeyAdmitted("mysql", <<"8", "0", "47-RDS", "20240208", "R4">>)
    /\ ~KeyAdmitted("mysql", <<"8", "0", "47-rds", "20240208", "R4">>)
    /\ ~KeyAdmitted("mysql", <<"8", "0", "047-RDS", "20240208">>)
    /\ KeyAdmitted("mysql", <<"8", "0", "46-RDS", "20000229">>)
    /\ KeyAdmitted("mysql", <<"8", "0", "46-RDS", "20240229">>)
    /\ ~KeyAdmitted("mysql", <<"8", "0", "46-RDS", "20260229">>)
    /\ ~KeyAdmitted("mysql", <<"8", "0", "46-RDS", "20260230">>)
    /\ ~KeyAdmitted("mysql", <<"8", "0", "46-RDS", "21000229">>)
    /\ ErrorFor(MysqlRdsInvalidStampFixture.input) = "InvalidEngineVersion"
    /\ KeyAdmitted("mysql", <<"8", "4", "13", "R5">>)
    /\ KeyAdmitted("mysql", <<"8", "4", "13", "R2">>)
    /\ KeyAdmitted("mysql", <<"8", "4", "13", "R10">>)
    /\ KeyErrorFor("mysql", <<"8", "4", "13", "R0">>) = "InvalidEngineVersion"
    /\ KeyErrorFor("mysql", <<"8", "4", "13", "R02">>) = "InvalidEngineVersion"
    /\ KeyAdmitted("mysql", <<"5", "7", "44-RDS", "20240208", "R2">>)
    /\ KeyAdmitted("mysql", <<"5", "7", "44-RDS", "20240208", "R10">>)
    /\ KeyErrorFor("mysql", <<"5", "7", "44-RDS", "20240208", "R0">>) = "InvalidEngineVersion"
    /\ KeyErrorFor("mysql", <<"5", "7", "44-RDS", "20240208", "R02">>) = "InvalidEngineVersion"
    /\ ~KeyAdmitted("mysql", <<"8", "4", "13", "r5">>)
    /\ ~KeyAdmitted("mysql", <<"5", "7", "44-RDS", "20240208", "r2">>)
    /\ MysqlR5Row.engine = "mysql" /\ MysqlR5Row.parts = <<"8", "4", "13", "R5">>
    /\ MysqlR5Row.kind = "StandardSupportEnd" /\ MysqlR5Row.date = D20310405
    /\ MysqlRdsR2Row.engine = "mysql"
    /\ MysqlRdsR2Row.parts = <<"5", "7", "44-RDS", "20240208", "R2">>
    /\ MysqlRdsR2Row.kind = "ExtendedSupportEnd" /\ MysqlRdsR2Row.date = D20311005
    /\ KeyAdmitted("mysql", <<"8", "0", "46-RDS", "20261202">>)
    /\ ~KeyAdmitted("mysql", <<"8", "0", "46-RDS", "202612020">>)
    /\ ~KeyAdmitted("mysql", <<"8", "0", "46-RDS", "20260230">>)
    /\ ~KeyAdmitted("mysql", <<"8", "0", "46-rds", "20261202">>)
    /\ MysqlRds20260624Row.parts = <<"8", "0", "46-RDS", "20260624">>
    /\ MysqlRds20261202Row.parts = <<"8", "0", "46-RDS", "20261202">>
    /\ MysqlRds20260624Row.kind = "ExtendedSupportEnd"
    /\ MysqlRds20261202Row.kind = "ExtendedSupportEnd"
    /\ MysqlRds20260624Row.date = D20270731
    /\ MysqlRds20261202Row.date = D20271231
    /\ KeyErrorFor("mysql", <<"8", "0", "46-RDS">>) = "InvalidEngineVersion"
    /\ KeyErrorFor("mysql", <<"8", "0", "46-RDS", "2026081">>) = "InvalidEngineVersion"
    /\ KeyErrorFor("mysql", <<"8", "0", "46-RDS", "202612020">>) = "InvalidEngineVersion"
    /\ KeyErrorFor("mysql", <<"8", "0", "46-RDS", "20260230">>) = "InvalidEngineVersion"
    /\ KeyErrorFor("mysql", <<"8", "0", "46-RDS", "20261202", "0">>) = "InvalidEngineVersion"
    /\ KeyErrorFor("mysql", <<"8", "0", "46-rds", "20261202">>) = "InvalidEngineVersion"
    /\ KeyErrorFor("mysql", <<"8", "4", "13", "r5">>) = "InvalidEngineVersion"
    /\ KeyErrorFor("mysql", <<"8", "4", "13", "R5", "extra">>) = "InvalidEngineVersion"
    /\ KeyErrorFor("mysql", <<"5", "7", "44-RDS", "20240208", "r2">>) = "InvalidEngineVersion"
    /\ KeyErrorFor("mysql", <<"5", "7", "44-RDS", "20240208", "R2", "extra">>) = "InvalidEngineVersion"

AuroraMysqlMinorGrammar ==
    /\ KeyAdmitted("aurora-mysql", <<"3", "04">>)
    /\ KeyAdmitted("aurora-mysql", <<"3", "04", "0">>)
    /\ ~KeyAdmitted("aurora-mysql", <<"3", "004", "0">>)
    /\ ~KeyAdmitted("aurora-mysql", <<"8", "0", "mysql_aurora", "3", "04">>)
    /\ KeyAdmitted("aurora-mysql", <<"8", "0", "mysql_aurora", "3", "04", "0">>)
    /\ ~KeyAdmitted("aurora-mysql", <<"8", "0", "mysql_aurora", "3", "004", "0">>)
    /\ KeyErrorFor("aurora-mysql", <<"8", "0", "mysql_aurora", "3", "0", "4">>) = "none"
    /\ KeyErrorFor("aurora-mysql", <<"8", "0", "mysql_aurora", "3", "0", "4", "0">>) = "InvalidEngineVersion"
    /\ AuroraMysqlMinorRow.parts = <<"3", "04">>
    /\ ErrorFor(AuroraMysqlMinorRow) = "none"
    /\ AuroraMysqlMinorRow.date = D20261031
    /\ AuroraMysqlMinorRow.kind = "StandardSupportEnd"
    /\ KeyErrorFor("aurora-mysql", <<"8", "0", "mysql_aurora", "3", "04">>) = "InvalidEngineVersion"
    /\ KeyErrorFor("aurora-mysql", <<"3", "04", "0">>) = "none"
    /\ KeyErrorFor("aurora-mysql", <<"3", "004", "0">>) = "InvalidEngineVersion"
    /\ AuroraMysqlVersionError(<<"3", "004">>) = "InvalidEngineVersion"
    /\ AuroraMysqlVersionError(<<"3", "04", "0">>) = "none"
    /\ AuroraMysqlVersionError(<<"3", "004", "0">>) = "InvalidEngineVersion"
    /\ AuroraMysqlVersionError(<<"8", "0", "mysql_aurora", "3", "04">>) = "InvalidEngineVersion"
    /\ AuroraMysqlVersionError(<<"8", "0", "wrong_marker", "3", "04", "0">>) = "InvalidEngineVersion"
    /\ KeyErrorFor("aurora-mysql", <<"8", "0", "mysql_aurora", "3", "04", "0">>) = "none"
    /\ KeyErrorFor("aurora-mysql", <<"8", "0", "mysql_aurora", "3", "0", "4">>) = "none"
    /\ KeyErrorFor("aurora-mysql", <<"8", "0", "mysql_aurora", "3", "0", "4", "0">>) = "InvalidEngineVersion"
    /\ KeyErrorFor("aurora-mysql", <<"8", "0", "mysql_aurora", "3", "004", "0">>) = "InvalidEngineVersion"
    /\ KeyAdmitted("aurora-mysql", <<"2", "11", "3">>)
    /\ KeyAdmitted("aurora-mysql", <<"5", "7", "mysql_aurora", "2", "11", "3">>)
    /\ ~KeyAdmitted("aurora-mysql", <<"2", "11", "3", "2">>)
    /\ ~KeyAdmitted("aurora-mysql", <<"5", "7", "mysql_aurora", "2", "11", "3", "2">>)
    /\ KeyAdmitted("aurora-mysql", <<"2", "12", "0", "1">>)
    /\ KeyAdmitted("aurora-mysql", <<"5", "7", "mysql_aurora", "2", "12", "0", "1">>)
    /\ ~KeyAdmitted("aurora-mysql", <<"2", "12", "0", "2">>)
    /\ ~KeyAdmitted("aurora-mysql", <<"5", "7", "mysql_aurora", "2", "12", "0", "2">>)
     /\ KeyAdmitted("aurora-mysql", <<"5", "7", "mysql_aurora", "2", "12", "4">>)
     /\ KeyAdmitted("aurora-mysql", <<"2", "11", "3">>)
     /\ KeyAdmitted("aurora-mysql", <<"5", "7", "mysql_aurora", "2", "11", "3">>)
     /\ ~KeyAdmitted("aurora-mysql", <<"2", "11", "3", "2">>)
     /\ ~KeyAdmitted("aurora-mysql", <<"5", "7", "mysql_aurora", "2", "11", "3", "2">>)
     /\ KeyAdmitted("aurora-mysql", <<"2", "12", "0", "1">>)
     /\ KeyAdmitted("aurora-mysql", <<"5", "7", "mysql_aurora", "2", "12", "0", "1">>)
     /\ ~KeyAdmitted("aurora-mysql", <<"2", "12", "0", "2">>)
     /\ ~KeyAdmitted("aurora-mysql", <<"5", "7", "mysql_aurora", "2", "12", "0", "2">>)
     /\ ErrorFor(AuroraMysql212BareHotfixRow) = "none"
    /\ ErrorFor(AuroraMysql212PrefixedHotfixRow) = "none"
    /\ LET bareTarget == [engine |-> "aurora-mysql", version |-> <<"2", "12", "0", "1">>,
                         kind |-> "StandardSupportEnd", date |-> D20310405, sourceId |-> "small-source"]
       IN /\ CalendarTarget(AuroraMysql212BareHotfixRow) = bareTarget
          /\ CalendarTarget(AuroraMysql212PrefixedHotfixRow) =
              [bareTarget EXCEPT !.version = <<"5", "7", "mysql_aurora", "2", "12", "0", "1">>]
    /\ KeyErrorFor("aurora-mysql", <<"2", "12", "0", "2">>) = "InvalidEngineVersion"
    /\ KeyErrorFor("aurora-mysql", <<"5", "7", "mysql_aurora", "2", "12", "0", "2">>) = "InvalidEngineVersion"
    /\ ~KeyAdmitted("aurora-mysql", <<"5", "07", "mysql_aurora", "2", "12", "0", "1">>)
    /\ KeyAdmitted("aurora-mysql", <<"8", "0", "mysql_aurora", "3", "05", "0">>)
    /\ KeyAdmitted("aurora-mysql", <<"8", "0", "mysql_aurora", "3", "05", "0", "1">>)
    /\ KeyAdmitted("aurora-mysql", <<"3", "05", "0", "1">>)
    /\ LET bareTarget == [engine |-> "aurora-mysql", version |-> <<"3", "05", "0", "1">>,
                         kind |-> "ExtendedSupportEnd", date |-> D20311005, sourceId |-> "aurora:8.0"]
       IN /\ CalendarTarget(AuroraMysqlBareHotfixRow) = bareTarget
          /\ CalendarTarget(AuroraMysqlPrefixedHotfixRow) =
              [bareTarget EXCEPT !.version = <<"8", "0", "mysql_aurora", "3", "05", "0", "1">>]
    /\ \A parts \in {<<"2", "05", "0", "1">>, <<"3", "04", "0", "1">>, <<"3", "5", "0", "1">>,
                    <<"3", "05", "1", "1">>, <<"3", "05", "0", "0">>, <<"3", "05", "0", "2">>,
                    <<"3", "05", "0", "01">>, <<"3", "05", "0", "1", "0">>} :
        KeyErrorFor("aurora-mysql", parts) = "InvalidEngineVersion"
    /\ KeyErrorFor("aurora-mysql", <<"3", "05", "x", "1">>) = "AmbiguousEngineVersion"
    /\ ~KeyAdmitted("aurora-mysql", <<"8", "0", "mysql_aurora", "3", "05", "0", "2">>)
    /\ ~KeyAdmitted("aurora-mysql", <<"8", "0", "mysql_aurora", "3", "05", "0", "01">>)
    /\ ~KeyAdmitted("aurora-mysql", <<"8", "0", "mysql_aurora", "3", "05", "0", "1", "0">>)
    /\ ~KeyAdmitted("aurora-mysql", <<"8", "0", "mysql_aurora", "3", "5", "0", "1">>)
    /\ KeyErrorFor("aurora-mysql", <<"8", "0", "mysql_aurora", "3", "05", "x", "1">>) = "AmbiguousEngineVersion"
    /\ ~KeyAdmitted("aurora-mysql", <<"5", "07", "mysql_aurora", "2", "12", "4">>)
    /\ ~KeyAdmitted("aurora-mysql", <<"8", "00", "mysql_aurora", "3", "04", "0">>)
    /\ ~KeyAdmitted("aurora-mysql", <<"8", "04", "mysql_aurora", "8", "4", "7">>)
    /\ ~KeyAdmitted("aurora-mysql", <<"8", "4", "mysql_aurora", "08", "4", "7">>)
    /\ \A parts \in AuroraMysqlCrossedVersions :
        KeyErrorFor("aurora-mysql", parts) = "InvalidEngineVersion"
    /\ KeyAdmitted("aurora-mysql", <<"8", "4", "mysql_aurora", "8", "4", "7">>)
    /\ ~KeyAdmitted("aurora-mysql", <<"8", "5", "mysql_aurora", "8", "4", "7">>)
    /\ ~KeyAdmitted("aurora-mysql", <<"8", "4", "mysql_aurora", "8", "5", "7">>)
    /\ ~KeyAdmitted("aurora-mysql", <<"8", "4", "mysql_aurora", "8", "04", "7">>)
    /\ ~KeyAdmitted("aurora-mysql", <<"8", "4", "mysql_aurora", "8", "4", "07">>)
    /\ ErrorFor(AuroraMysql84Row) = "none"
    /\ AuroraMysql84Row.engine = "aurora-mysql"
    /\ AuroraMysql84Row.parts = <<"8", "4", "mysql_aurora", "8", "4", "7">>
    /\ AuroraMysql84Row.kind = "StandardSupportEnd"
    /\ AuroraMysql84Row.date = D20310405
    /\ CalendarTarget(AuroraMysql84Row) =
        [engine |-> "aurora-mysql", version |-> <<"8", "4", "mysql_aurora", "8", "4", "7">>,
         kind |-> "StandardSupportEnd", date |-> D20310405,
         sourceId |-> "rds:aurora-mysql:8.4.mysql_aurora.8.4.7:standard"]
    /\ ErrorFor(AuroraMysqlLegacyRow) = "none"
    /\ AuroraMysqlLegacyRow.parts = <<"8", "0", "mysql_aurora", "3", "04", "0">>
    /\ CalendarTarget(AuroraMysql84Row) # CalendarTarget(AuroraMysqlLegacyRow)
    /\ ErrorFor(AuroraMysql84WrongOuterMinorFixture.input) = "InvalidEngineVersion"
    /\ ErrorFor(AuroraMysql84WrongMinorFixture.input) = "InvalidEngineVersion"
    /\ ErrorFor(AuroraMysql84PaddedMinorFixture.input) = "InvalidEngineVersion"
    /\ ErrorFor(AuroraMysql84PaddedPatchFixture.input) = "InvalidEngineVersion"
    /\ ErrorFor(AuroraMysql84ExtraPartFixture.input) = "InvalidEngineVersion"
    /\ KeyAdmitted("aurora-mysql", <<"8", "4", "7", "1">>)
    /\ AuroraMysql84HotfixForm(<<"8", "4", "7", "2">>)
    /\ KeyAdmitted("aurora-mysql", <<"8", "4", "7", "2">>)
    /\ KeyAdmitted("aurora-mysql", <<"8", "4", "8", "2">>)
    /\ KeyAdmitted("aurora-mysql", <<"8", "4", "0", "2">>)
    /\ ~KeyAdmitted("aurora-mysql", <<"8", "4", "7", "02">>)
    /\ ~KeyAdmitted("aurora-mysql", <<"8", "4", "7", "0">>)
    /\ ~KeyAdmitted("aurora-mysql", <<"8", "4", "7", "00">>)
    /\ ~KeyAdmitted("aurora-mysql", <<"8", "4", "08", "2">>)
    /\ ~KeyAdmitted("aurora-mysql", <<"8", "4", "x", "2">>)
    /\ ErrorFor(AuroraMysql84BareHotfixRow) = "none"
    /\ ErrorFor(AuroraMysql84BareHotfixTwoRow) = "none"
    /\ CalendarTarget(AuroraMysql84BareHotfixRow) # CalendarTarget(AuroraMysql84BareHotfixTwoRow)
    /\ CalendarTarget(AuroraMysql84BareHotfixTwoRow) =
        [engine |-> "aurora-mysql", version |-> <<"8", "4", "7", "2">>,
         kind |-> "StandardSupportEnd", date |-> D20310405,
         sourceId |-> "rds:aurora-mysql:8.4.7.2:standard"]
    /\ CalendarTarget(AuroraMysql84BareHotfixTwoRow) # CalendarTarget(AuroraMysql84BareHotfixRow)
    /\ CalendarTarget(AuroraMysql84BareHotfixTwoRow) # CalendarTarget(AuroraMysql84Row)
    /\ \A parts \in {<<"8", "4", "7", "01">>,
                     <<"8", "04", "7", "1">>, <<"8", "4", "7", "1", "0">>,
                     <<"8", "4", "mysql_aurora", "8", "4", "7", "1">>} :
        KeyErrorFor("aurora-mysql", parts) = "InvalidEngineVersion"
    /\ KeyAdmitted("aurora-mysql", <<"8", "4", "8", "1">>)
    /\ KeyErrorFor("aurora-mysql", <<"8", "4", "7", "02">>) = "InvalidEngineVersion"
    /\ KeyErrorFor("mysql", <<"8", "4", "7", "1">>) = "InvalidEngineVersion"

MysqlMajorPatchDistinction ==
    /\ KeyAdmitted("mysql", <<"8", "4">>)
    /\ KeyAdmitted("mysql", <<"8", "4", "0">>)
    /\ MysqlMajorRow.parts # MysqlPatchRow.parts
    /\ ErrorFor(MysqlMajorRow) = "none"
    /\ ErrorFor(MysqlPatchRow) = "none"
    /\ MergedVersion(MysqlPatchRow) # MysqlPatchRow.parts
MariadbTrackDistinction ==
    /\ KeyAdmitted("mariadb", <<"10", "6">>)
    /\ KeyAdmitted("mariadb", <<"10", "6", "28">>)
    /\ MariadbTrackRow.parts # MariadbPatchRow.parts
    /\ ErrorFor(MariadbTrackRow) = "none"
    /\ ErrorFor(MariadbPatchRow) = "none"
PostgresFormDistinction ==
    /\ KeyAdmitted("postgres", <<"17">>)
    /\ KeyAdmitted("postgres", <<"17", "2">>)
    /\ KeyAdmitted("postgres", <<"17", "2", "0">>)
    /\ KeyAdmitted("postgres", <<"13", "23-rds", "20260819">>)
    /\ KeyAdmitted("postgres", <<"17", "2", "23-rds", "20260819">>)
    /\ KeyAdmitted("postgres", <<"18", "4-R2">>)
    /\ KeyAdmitted("postgres", <<"18", "4-R10">>)
    /\ KeyAdmitted("postgres", <<"17", "2", "4-R2">>)
    /\ PostgresRThreePartRow.parts = <<"17", "2", "4-R2">>
    /\ CalendarTarget(PostgresRThreePartRow) =
        [engine |-> "postgres", version |-> <<"17", "2", "4-R2">>, kind |-> "StandardSupportEnd",
         date |-> D20310405, sourceId |-> "rds:postgres:17.2.4:standard"]
    /\ CalendarTarget(PostgresAmbiguityFirstRow) =
        [engine |-> "postgres", version |-> <<"17", "1">>, kind |-> "StandardSupportEnd",
         date |-> D20310405, sourceId |-> "rds:postgres:17:consumer-replay"]
    /\ CalendarTarget(PostgresRThreePartRow) # CalendarTarget(PostgresDottedRow)
    /\ CalendarTarget(OracleMajorRow) # CalendarTarget(OracleDottedRow)
AuroraPostgresFormDistinction ==
    /\ KeyAdmitted("aurora-postgresql", <<"13">>)
    /\ KeyAdmitted("aurora-postgresql", <<"17">>)
    /\ KeyAdmitted("aurora-postgresql", <<"17", "2">>)
    /\ AuroraPostgresMajorRow.engine = "aurora-postgresql"
    /\ AuroraPostgresMajorRow.parts = <<"13">>
    /\ AuroraPostgresMajorRow.kind = "StandardSupportEnd"
    /\ AuroraPostgresMajorRow.date = D20260228
    /\ ErrorFor(AuroraPostgresMajorRow) = "none"
    /\ KeyAdmitted("aurora-postgresql", <<"16", "11-limitless">>)
    /\ ~KeyAdmitted("aurora-postgresql", <<"16", "11-Limitless">>)
    /\ ~KeyAdmitted("aurora-postgresql", <<"16", "11-limitless-extra">>)
    /\ ~KeyAdmitted("aurora-postgresql", <<"16", "11", "2-limitless">>)
    /\ AuroraPostgresLimitlessRow.engine = "aurora-postgresql"
    /\ AuroraPostgresLimitlessRow.parts = <<"16", "11-limitless">>
    /\ AuroraPostgresLimitlessRow.kind = "StandardSupportEnd"
    /\ AuroraPostgresLimitlessRow.date = D20260228
    /\ ErrorFor(AuroraPostgresLimitlessRow) = "none"
    /\ AuroraPostgresMajorRow.parts # AuroraPostgresDottedRow.parts
    /\ ErrorFor(AuroraPostgresMajorRow) = "none"
    /\ ErrorFor(AuroraPostgresDottedRow) = "none"

SequenceDiscipline ==
    LET firstCount == FirstPublicationCount(firstPublication) IN
        /\ (phase \in {"first", "repeat", "adverse"} => recoveryCase = "generic")
        /\ (phase = "first" =>
            /\ attempts = 0 /\ successes = 0 /\ currentFixture = NoFixture
            /\ firstPublication = NoRow /\ published = NoRow /\ outcome = "none" /\ error = "none")
        /\ (phase = "repeat" =>
            /\ firstCount = 2 /\ attempts = 1 /\ successes = 1 /\ firstPublication # NoRow
            /\ currentFixture.input = firstPublication /\ published = firstPublication
            /\ outcome = "accepted" /\ error = "none")
        /\ (phase = "adverse" =>
            /\ attempts = firstCount /\ successes = firstCount /\ firstPublication # NoRow
            /\ currentFixture.input = firstPublication /\ published = firstPublication
            /\ outcome = "accepted" /\ error = "none")
        /\ (phase = "recover" =>
            /\ attempts = firstCount + 1 /\ successes = firstCount /\ firstPublication # NoRow
            /\ currentFixture \in RejectionFixtures /\ PublicationCleared
            /\ outcome = "rejected" /\ error # "none"
            /\ recoveryCase = RecoveryCaseFor(firstPublication, currentFixture, error))
        /\ (phase = "done" =>
            /\ attempts = firstCount + 2 /\ successes = firstCount + 1 /\ firstPublication # NoRow
            /\ currentFixture = Fixture(RecoveryRow(firstPublication, recoveryCase), "none")
            /\ outcome = "accepted" /\ error = "none")
AuroraMysql84RecoveryResult ==
    /\ firstPublication = AuroraMysql84Row
    /\ currentFixture = Fixture(AuroraMysql84RecoveryRow, "none")
    /\ outcome = "accepted" /\ error = "none" /\ published = AuroraMysql84RecoveryRow
    /\ calendarTarget =
        [engine |-> "aurora-mysql", version |-> <<"8", "4", "mysql_aurora", "8", "4", "8">>,
         kind |-> "ExtendedSupportEnd", date |-> D20311005,
         sourceId |-> "rds:aurora-mysql:8.4.mysql_aurora.8.4.8:extended"]
    /\ StandardMilestone = "absent" /\ ExtendedMilestone = "2031-10-05"
ReachedAuroraMysql84MalformedRejection ==
    /\ phase = "recover" /\ attempts = 2 /\ successes = 1
    /\ firstPublication = AuroraMysql84Row
    /\ currentFixture = AuroraMysql84PaddedPatchFixture
    /\ outcome = "rejected" /\ error = "InvalidEngineVersion"
    /\ PublicationCleared
NotReachedAuroraMysql84MalformedRejection == ~ReachedAuroraMysql84MalformedRejection
ReachedRejectionAfterReplay(first, rejected) ==
    /\ phase = "recover" /\ attempts = 3 /\ successes = 2
    /\ firstPublication = first /\ currentFixture = rejected
    /\ outcome = "rejected" /\ error = "InvalidEngineVersion"
    /\ PublicationCleared
ReachedAuroraMysql84BareHotfixRejection ==
    LET target == [engine |-> "aurora-mysql", version |-> <<"8", "4", "7", "2">>,
                   kind |-> "StandardSupportEnd", date |-> D20310405,
                   sourceId |-> "rds:aurora-mysql:8.4.7.2:standard"]
    IN /\ ReachedRejectionAfterReplay(AuroraMysql84BareHotfixTwoRow,
                                      AuroraMysql84BareHotfixNeighborFixture)
       /\ firstPublication.engine = "aurora-mysql"
       /\ firstPublication.parts = <<"8", "4", "7", "2">>
       /\ firstPublication.kind = "StandardSupportEnd"
       /\ firstPublication.date = D20310405
       /\ currentFixture.input.engine = "aurora-mysql"
       /\ currentFixture.input.parts = <<"8", "4", "7", "02">>
       /\ consumerHistory = <<target, target>>
NotReachedAuroraMysql84BareHotfixRejection == ~ReachedAuroraMysql84BareHotfixRejection
LegacyAuroraReplayTarget == [engine |-> "aurora", version |-> <<"5", "6", "10a">>,
    kind |-> "ExtendedSupportEnd", date |-> D20311005, sourceId |-> "small-source"]
LegacyAuroraConsumerTarget == [engine |-> "aurora", version |-> <<"5", "6", "10a">>,
    kind |-> "StandardSupportEnd", date |-> D20310405, sourceId |-> "rds:aurora:5.6.10a:standard"]
LegacyAuroraRecoveryTarget == [engine |-> "aurora", version |-> <<"5", "6", "10">>,
    kind |-> "ExtendedSupportEnd", date |-> D20311005, sourceId |-> "rds:aurora:5.6.10:extended"]
CustomOracleReleaseTarget == [engine |-> "custom-oracle-ee",
    version |-> <<"19", "0", "0", "0", "ru-2024-04", "rur-2024-04", "r1">>,
    kind |-> "StandardSupportEnd", date |-> D20310405,
    sourceId |-> "rds:custom-oracle-ee:19.0.0.0.ru-2024-04.rur-2024-04.r1:standard"]
CustomOracleReleaseRecoveryTarget == [engine |-> "custom-oracle-ee",
    version |-> <<"19", "0", "0", "0", "ru-2024-05", "rur-2024-05", "r1">>,
    kind |-> "ExtendedSupportEnd", date |-> D20311005,
    sourceId |-> "rds:custom-oracle-ee:19.0.0.0.ru-2024-05.rur-2024-05.r1:extended"]
ReachedLegacyAuroraReplay ==
    /\ phase = "adverse" /\ attempts = 2 /\ successes = 2
    /\ firstPublication = LegacyAuroraRow /\ currentFixture = Fixture(LegacyAuroraRow, "none")
    /\ outcome = "accepted" /\ error = "none" /\ published = LegacyAuroraRow
    /\ calendarTarget = LegacyAuroraReplayTarget
    /\ StandardMilestone = "absent" /\ ExtendedMilestone = "2031-10-05"
    /\ consumerHistory = <<LegacyAuroraReplayTarget, LegacyAuroraReplayTarget>>
NotReachedLegacyAuroraReplay == ~ReachedLegacyAuroraReplay
LegacyAuroraFirstHistory(first) ==
    IF first = LegacyAuroraRow THEN <<LegacyAuroraReplayTarget, LegacyAuroraReplayTarget>>
    ELSE <<LegacyAuroraConsumerTarget>>
ReachedReleaseRejection(first, rejected, history) ==
    /\ phase = "recover" /\ attempts = Len(history) + 1 /\ successes = Len(history)
    /\ firstPublication = first /\ currentFixture = rejected
    /\ outcome = "rejected" /\ error = "InvalidEngineVersion" /\ PublicationCleared
    /\ consumerHistory = history
ReachedLegacyAuroraCaseRejection(first) ==
    ReachedReleaseRejection(first, LegacyAuroraCaseFixture, LegacyAuroraFirstHistory(first))
ReachedCustomOracleReleaseRejection(rejected) ==
    ReachedReleaseRejection(CustomOracleReleaseRow, rejected, <<CustomOracleReleaseTarget>>)
NotReachedCustomOracleMalformedRelease == ~ReachedCustomOracleReleaseRejection(CustomOracleMalformedReleaseFixture)
ReachedCustomOracleReleaseRecovery(recovery) ==
    /\ phase = "done" /\ attempts = 3 /\ successes = 2
    /\ firstPublication = CustomOracleReleaseRow /\ recoveryCase = recovery
    /\ currentFixture = Fixture(CustomOracleReleaseRecoveryRow, "none")
    /\ outcome = "accepted" /\ error = "none" /\ published = CustomOracleReleaseRecoveryRow
    /\ calendarTarget = CustomOracleReleaseRecoveryTarget
    /\ StandardMilestone = "absent" /\ ExtendedMilestone = "2031-10-05"
    /\ consumerHistory = <<CustomOracleReleaseTarget, CustomOracleReleaseRecoveryTarget>>
NotReachedCustomOracleMalformedReleaseRecovery ==
    ~ReachedCustomOracleReleaseRecovery("custom-oracle-malformed-release")
NotReachedCustomOracleSwappedTagsRecovery ==
    ~ReachedCustomOracleReleaseRecovery("custom-oracle-swapped-tags")
NotReachedCustomOracleDisplacedRuRecovery ==
    ~ReachedCustomOracleReleaseRecovery("custom-oracle-displaced-ru")
NotReachedCustomOracleDisplacedRurRecovery ==
    ~ReachedCustomOracleReleaseRecovery("custom-oracle-displaced-rur")
ReachedLegacyAuroraRecoveryFor(first) ==
    LET history == LegacyAuroraFirstHistory(first)
    IN /\ phase = "done" /\ attempts = Len(history) + 2 /\ successes = Len(history) + 1
       /\ firstPublication = first /\ recoveryCase = "legacy-aurora-case"
       /\ currentFixture = Fixture(LegacyAuroraRecoveryRow, "none")
       /\ outcome = "accepted" /\ error = "none" /\ published = LegacyAuroraRecoveryRow
       /\ calendarTarget = LegacyAuroraRecoveryTarget
       /\ StandardMilestone = "absent" /\ ExtendedMilestone = "2031-10-05"
       /\ consumerHistory = Append(history, LegacyAuroraRecoveryTarget)
NotReachedLegacyAuroraRecovery == ~ReachedLegacyAuroraRecoveryFor(LegacyAuroraConsumerRow)
NotReachedLegacyAuroraReplayRecovery == ~ReachedLegacyAuroraRecoveryFor(LegacyAuroraRow)
ReleaseRecoveryStep ==
    (phase = "recover" /\ phase' = "done") =>
        /\ IF firstPublication \in LegacyAuroraFirstRows /\ currentFixture = LegacyAuroraCaseFixture THEN
               \E first \in LegacyAuroraFirstRows :
                   /\ ReachedLegacyAuroraCaseRejection(first)
                   /\ ReachedLegacyAuroraRecoveryFor(first)'
           ELSE /\ recoveryCase' # "legacy-aurora-case" /\ published' # LegacyAuroraRecoveryRow
        /\ IF firstPublication = CustomOracleReleaseRow /\ currentFixture \in CustomOracleReleaseRejections THEN
               \E path \in CustomOracleReleasePaths :
                   /\ currentFixture = path[1]
                   /\ ReachedCustomOracleReleaseRejection(path[1])
                   /\ ReachedCustomOracleReleaseRecovery(path[2])'
           ELSE /\ recoveryCase' \notin CustomOracleReleaseRecoveryCases
                /\ published' # CustomOracleReleaseRecoveryRow
ReleaseRecoveryFollowsRejection == [][ReleaseRecoveryStep]_vars
ReachedAuroraMysql211BareRejection ==
    /\ ReachedRejectionAfterReplay(AuroraMysql211BareRow, AuroraMysql211BareExtraPartFixture)
    /\ firstPublication.parts = <<"2", "11", "3">>
    /\ currentFixture.input.parts = <<"2", "11", "3", "2">>
    /\ firstPublication.engine = currentFixture.input.engine
    /\ firstPublication.kind = currentFixture.input.kind
    /\ firstPublication.date = currentFixture.input.date
ReachedAuroraMysql211PrefixedRejection ==
    /\ ReachedRejectionAfterReplay(AuroraMysql211PrefixedRow, AuroraMysql211PrefixedExtraPartFixture)
    /\ firstPublication.parts = <<"5", "7", "mysql_aurora", "2", "11", "3">>
    /\ currentFixture.input.parts = <<"5", "7", "mysql_aurora", "2", "11", "3", "2">>
    /\ firstPublication.engine = currentFixture.input.engine
    /\ firstPublication.kind = currentFixture.input.kind
    /\ firstPublication.date = currentFixture.input.date
ReachedAuroraMysql212BareRejection ==
    /\ ReachedRejectionAfterReplay(AuroraMysql212BareHotfixRow, AuroraMysql212BareHotfixNeighborFixture)
    /\ firstPublication.parts = <<"2", "12", "0", "1">>
    /\ currentFixture.input.parts = <<"2", "12", "0", "2">>
    /\ firstPublication.engine = currentFixture.input.engine
    /\ firstPublication.kind = currentFixture.input.kind
    /\ firstPublication.date = currentFixture.input.date
ReachedAuroraMysql212PrefixedRejection ==
    /\ ReachedRejectionAfterReplay(AuroraMysql212PrefixedHotfixRow, AuroraMysql212PrefixedHotfixNeighborFixture)
    /\ firstPublication.parts = <<"5", "7", "mysql_aurora", "2", "12", "0", "1">>
    /\ currentFixture.input.parts = <<"5", "7", "mysql_aurora", "2", "12", "0", "2">>
    /\ firstPublication.engine = currentFixture.input.engine
    /\ firstPublication.kind = currentFixture.input.kind
    /\ firstPublication.date = currentFixture.input.date
ReachedCustomOracleCevRejection ==
    /\ ReachedRejectionAfterReplay(CevCustomOracleRow,
        Fixture(CevConsecutivePeriodRow, "InvalidEngineVersion"))
    /\ firstPublication.engine = "custom-oracle-ee"
    /\ firstPublication.parts = <<"19", "my_cev1">>
    /\ firstPublication.kind = "ExtendedSupportEnd"
    /\ firstPublication.date = D20310405
    /\ currentFixture.input.engine = "custom-oracle-ee"
    /\ currentFixture.input.parts = <<"19", "", "cdb_cev1">>
    /\ currentFixture.input.kind = "ExtendedSupportEnd"
    /\ currentFixture.input.date = D20311005
NotReachedCustomSqlServerCevRejection ==
    ~ReachedRejectionAfterReplay(CustomSqlServerCev16Row, CustomSqlServerCevUppercaseFixture)
ReachedSqlServerCevReplay(row, target, standard, extended) ==
    /\ phase = "adverse" /\ attempts = 2 /\ successes = 2
    /\ firstPublication = row /\ currentFixture = Fixture(row, "none")
    /\ outcome = "accepted" /\ error = "none" /\ published = row
    /\ calendarTarget = target
    /\ StandardMilestone = standard /\ ExtendedMilestone = extended
NotReachedCustomSqlServerCevMultipart ==
    ~ReachedSqlServerCevReplay(CustomSqlServerCevMultipartRow,
        [engine |-> "custom-sqlserver-web", version |-> <<"16", "00", "4215", "2", "my_cev1", "release-2">>,
         kind |-> "ExtendedSupportEnd", date |-> D20311005, sourceId |-> "small-source"],
        "absent", "2031-10-05")
NotReachedSqlServerDevEeCev ==
    ~ReachedSqlServerCevReplay(SqlServerDevEeCevRow,
        [engine |-> "sqlserver-dev-ee", version |-> <<"16", "00", "4215", "2", "my_cev1">>,
         kind |-> "StandardSupportEnd", date |-> D20310405, sourceId |-> "small-source"],
        "2031-04-05", "absent")
NotReachedSqlServerDevSeCev ==
    ~ReachedSqlServerCevReplay(SqlServerDevSeCevRow,
        [engine |-> "sqlserver-dev-se", version |-> <<"17", "00", "4075", "5", "cev-dev-se-ss2025-cu8">>,
         kind |-> "StandardSupportEnd", date |-> D20310405, sourceId |-> "small-source"],
        "2031-04-05", "absent")
NotReachedCustomSqlServerCevAtCap ==
    ~ReachedSqlServerCevReplay(CustomSqlServerCevAtCapRow,
        [engine |-> "custom-sqlserver-ee",
         version |-> <<"16", "00", "4215", "2", "0123456789012345678901234567890123456">>,
         kind |-> "StandardSupportEnd", date |-> D20310405, sourceId |-> "small-source"],
        "2031-04-05", "absent")
NotReachedCustomSqlServerCevOverCapRejection ==
    ~ReachedRejectionAfterReplay(CustomSqlServerCevAtCapRow, CustomSqlServerCevOverCapFixture)
NotReachedCustomSqlServerCevEmptySegmentRejection ==
    ~ReachedRejectionAfterReplay(CustomSqlServerCevMultipartRow, CustomSqlServerCevEmptySegmentFixture)
ReachedSqlServerDeveloperPolicy(engine) ==
    ReachedRejectionAfterReplay(SqlServerDeveloperCevAtCapRow(engine), SqlServerDeveloperCevOverCapFixture(engine))
NotReachedSqlServerDeveloperEePolicy == ~ReachedSqlServerDeveloperPolicy("sqlserver-dev-ee")
NotReachedSqlServerDeveloperSePolicy == ~ReachedSqlServerDeveloperPolicy("sqlserver-dev-se")
NotReachedCustomSqlServerTaggedOverCap ==
    ~ReachedRejectionAfterReplay(SqlServerBoundaryRow("custom-sqlserver-ee", SqlServerVTagAtCevCapSuffix),
        SqlServerBoundaryRejection("custom-sqlserver-ee", SqlServerVTagOverCevCapSuffix))
SqlServer61ByteTagTarget == [engine |-> "sqlserver-ee",
    version |-> <<"16", "00", "4215", "2", SqlServerVTagOverDeveloperCevCapSuffix>>,
    kind |-> "StandardSupportEnd", date |-> D20310405, sourceId |-> "small-source"]
SqlServer61ByteTagReplayHistory == <<SqlServer61ByteTagTarget, SqlServer61ByteTagTarget>>
PostgresCalendarKeyAtCapTarget == [engine |-> "postgres", version |-> <<"17", BigNum, "77">>,
    kind |-> "StandardSupportEnd", date |-> D20300228, sourceId |-> "small-source"]
ReachedSqlServer61ByteTag ==
    /\ phase = "adverse" /\ attempts = 2 /\ successes = 2
    /\ firstPublication = SqlServer61ByteTagRow
    /\ currentFixture = SqlServer61ByteTagFixture
    /\ published = SqlServer61ByteTagRow /\ outcome = "accepted" /\ error = "none"
    /\ KeyLen(SqlServer61ByteTagRow.parts) = 61
    /\ calendarTarget = SqlServer61ByteTagTarget
    /\ consumerHistory = SqlServer61ByteTagReplayHistory
NotReachedSqlServerStandardPolicy == ~ReachedSqlServer61ByteTag
Reached257ByteRejectionAfterReplay(first, history) ==
    /\ ReachedRejectionAfterReplay(first, PostgresCalendarKeyOverCapFixture)
    /\ currentFixture.input.parts = <<"17", BigNum, "777">>
    /\ KeyLen(currentFixture.input.parts) = MaxCalendarKeyBytes + 1
    /\ consumerHistory = history
Reached257ByteKeyRejection == Reached257ByteRejectionAfterReplay(SqlServer61ByteTagRow, SqlServer61ByteTagReplayHistory)
NotReached257ByteKeyRejection == ~Reached257ByteKeyRejection
ReachedPostgres257ByteKeyAlternateRejection ==
    /\ Reached257ByteRejectionAfterReplay(PostgresCalendarKeyAtCapRow,
          <<PostgresCalendarKeyAtCapTarget, PostgresCalendarKeyAtCapTarget>>)
    /\ KeyLen(firstPublication.parts) = MaxCalendarKeyBytes
NotReachedPostgres257ByteKeyAlternateRejection == ~ReachedPostgres257ByteKeyAlternateRejection
Reached257ByteKeyRecovery ==
    /\ phase = "done" /\ attempts = 4 /\ successes = 3
    /\ recoveryCase = "postgres-key-over-cap" /\ firstPublication = SqlServer61ByteTagRow
    /\ currentFixture = Fixture(PostgresCalendarKeyAtCapRow, "none")
    /\ outcome = "accepted" /\ error = "none" /\ published = PostgresCalendarKeyAtCapRow
    /\ calendarTarget = PostgresCalendarKeyAtCapTarget
    /\ KeyLen(published.parts) = MaxCalendarKeyBytes
    /\ StandardMilestone = "2030-02-28" /\ ExtendedMilestone = "absent"
    /\ consumerHistory = Append(SqlServer61ByteTagReplayHistory, PostgresCalendarKeyAtCapTarget)
NotReached257ByteKeyRecovery == ~Reached257ByteKeyRecovery
ReachedSqlServerUnrelatedRejection ==
    /\ ReachedRejectionAfterReplay(SqlServer61ByteTagRow, PostgresRThreePartR02Fixture)
    /\ consumerHistory = SqlServer61ByteTagReplayHistory
ReachedSqlServerUnrelatedRejectionRecovery ==
    /\ phase = "done" /\ attempts = 4 /\ successes = 3
    /\ recoveryCase = "generic" /\ firstPublication = SqlServer61ByteTagRow
    /\ currentFixture = Fixture(HappyRow, "none")
    /\ outcome = "accepted" /\ error = "none" /\ published = HappyRow
    /\ calendarTarget = CalendarTarget(HappyRow)
    /\ consumerHistory = Append(SqlServer61ByteTagReplayHistory, CalendarTarget(HappyRow))
NotReachedSqlServerUnrelatedRejectionRecovery == ~ReachedSqlServerUnrelatedRejectionRecovery
KeyCapRecoveryStep ==
    (phase = "recover" /\ phase' = "done") =>
        IF firstPublication = SqlServer61ByteTagRow /\ currentFixture = PostgresCalendarKeyOverCapFixture THEN
            /\ Reached257ByteKeyRejection /\ Reached257ByteKeyRecovery'
        ELSE
            /\ recoveryCase' # "postgres-key-over-cap" /\ published' # PostgresCalendarKeyAtCapRow
            /\ (firstPublication = SqlServer61ByteTagRow /\ currentFixture = PostgresRThreePartR02Fixture =>
                ReachedSqlServerUnrelatedRejection /\ ReachedSqlServerUnrelatedRejectionRecovery')
KeyCapRecoveryFollowsRejection == [][KeyCapRecoveryStep]_vars
RecoveryPreservesPriorConsumerHistory ==
    (phase = "done") =>
        LET firstCount == FirstPublicationCount(firstPublication)
            original == CalendarTarget(firstPublication)
        IN /\ Len(consumerHistory) = firstCount + 1
           /\ \A i \in 1..firstCount : consumerHistory[i] = original
           /\ consumerHistory[firstCount + 1] = CalendarTarget(published)
NotReachedAuroraMysqlBareHotfixNeighborRejection ==
    ~ReachedRejectionAfterReplay(AuroraMysqlBareHotfixRow, AuroraMysqlBareHotfixNeighborFixture)
NotReachedAuroraMysqlPrefixedHotfixNeighborRejection ==
    ~ReachedRejectionAfterReplay(AuroraMysqlPrefixedHotfixRow, AuroraMysqlPrefixedHotfixNeighborFixture)
ReachedAuroraMysql84Recovery ==
    /\ phase = "done" /\ attempts = 3 /\ successes = 2
    /\ recoveryCase = "aurora-mysql-84" /\ AuroraMysql84RecoveryResult
NotReachedAuroraMysql84Recovery == ~ReachedAuroraMysql84Recovery
PostgresR3RecoveryResult ==
    /\ firstPublication = PostgresRThreePartRow
    /\ currentFixture = Fixture(PostgresRThreePartR3Row, "none")
    /\ outcome = "accepted" /\ error = "none" /\ published = PostgresRThreePartR3Row
    /\ calendarTarget = [engine |-> "postgres", version |-> <<"17", "2", "4-R3">>,
                          kind |-> "StandardSupportEnd", date |-> D20310405,
                          sourceId |-> "rds:postgres:17.2.4:standard"]
    /\ StandardMilestone = "2031-04-05" /\ ExtendedMilestone = "absent"
PostgresAmbiguityRecoveryResult ==
    /\ firstPublication = PostgresAmbiguityFirstRow
    /\ currentFixture = Fixture(PostgresAmbiguityRecoveryRow, "none")
    /\ outcome = "accepted" /\ error = "none" /\ published = PostgresAmbiguityRecoveryRow
    /\ calendarTarget = [engine |-> "postgres", version |-> <<"17", "2">>,
                          kind |-> "ExtendedSupportEnd", date |-> D20311005,
                          sourceId |-> "rds:postgres:17:consumer-replay"]
    /\ StandardMilestone = "absent" /\ ExtendedMilestone = "2031-10-05"
RecoveryPublishesDistinctVersion == (phase = "done") =>
    /\ published = RecoveryRow(firstPublication, recoveryCase)
    /\ <<published.engine, published.parts>> # <<firstPublication.engine, firstPublication.parts>>
    /\ calendarTarget = CalendarTarget(published)
    /\ consumerHistory[1] = CalendarTarget(firstPublication)
    /\ consumerHistory[Len(consumerHistory)] = CalendarTarget(published)
    /\ Len(consumerHistory) = successes
    /\ (recoveryCase = "major-ambiguity" => PostgresAmbiguityRecoveryResult)
    /\ (recoveryCase = "legacy-aurora-case" => calendarTarget = LegacyAuroraRecoveryTarget)
    /\ (recoveryCase \in CustomOracleReleaseRecoveryCases => calendarTarget = CustomOracleReleaseRecoveryTarget)
    /\ (recoveryCase = "postgres-r02" => PostgresR3RecoveryResult)
    /\ (recoveryCase = "aurora-mysql-84" => AuroraMysql84RecoveryResult)
    /\ (recoveryCase = "aurora-mysql-211-bare" => calendarTarget.version = <<"2", "11", "4">>)
    /\ (recoveryCase = "aurora-mysql-211-prefixed" =>
        calendarTarget.version = <<"5", "7", "mysql_aurora", "2", "11", "4">>)
    /\ (recoveryCase = "aurora-mysql-212-bare" => calendarTarget.version = <<"2", "12", "4">>)
    /\ (recoveryCase = "aurora-mysql-212-prefixed" =>
        calendarTarget.version = <<"5", "7", "mysql_aurora", "2", "12", "4">>)
    /\ (recoveryCase = "custom-oracle-cev" =>
        calendarTarget.engine = "custom-oracle-ee-cdb" /\ calendarTarget.version = <<"19", "cdb_cev1">>)
    /\ (recoveryCase = "aurora-mysql-211-bare" =>
        /\ published = AuroraMysql211BareRecoveryRow
        /\ calendarTarget.engine = "aurora-mysql"
        /\ calendarTarget.version = <<"2", "11", "4">>
        /\ calendarTarget.kind = "ExtendedSupportEnd"
        /\ calendarTarget.date = D20311005)
    /\ (recoveryCase = "aurora-mysql-211-prefixed" =>
        /\ published = AuroraMysql211PrefixedRecoveryRow
        /\ calendarTarget.version = <<"5", "7", "mysql_aurora", "2", "11", "4">>
        /\ calendarTarget.kind = "ExtendedSupportEnd"
        /\ calendarTarget.date = D20311005)
    /\ (recoveryCase = "aurora-mysql-212-bare" =>
        /\ published = AuroraMysql212BareRecoveryRow
        /\ calendarTarget.version = <<"2", "12", "4">>
        /\ calendarTarget.kind = "ExtendedSupportEnd"
        /\ calendarTarget.date = D20311005)
    /\ (recoveryCase = "aurora-mysql-212-prefixed" =>
        /\ published = AuroraMysql212PrefixedRecoveryRow
        /\ calendarTarget.version = <<"5", "7", "mysql_aurora", "2", "12", "4">>
        /\ calendarTarget.kind = "ExtendedSupportEnd"
        /\ calendarTarget.date = D20311005)
    /\ (recoveryCase = "custom-oracle-cev" =>
        /\ published = CevCustomOracleRecoveryRow
        /\ calendarTarget.engine = "custom-oracle-ee-cdb"
        /\ calendarTarget.version = <<"19", "cdb_cev1">>
        /\ calendarTarget.kind = "StandardSupportEnd"
        /\ calendarTarget.date = D20311005)
ReachedHappy ==
    /\ phase = "adverse" /\ attempts = 2 /\ successes = 2
    /\ firstPublication = HappyReplayRow /\ currentFixture.input = HappyReplayRow
    /\ outcome = "accepted" /\ error = "none" /\ published = HappyReplayRow
    /\ calendarTarget = [engine |-> "postgres", version |-> <<"17">>,
                          kind |-> "StandardSupportEnd", date |-> D20310405,
                          sourceId |-> "rds:postgres:17:standard"]
    /\ StandardMilestone = "2031-04-05" /\ ExtendedMilestone = "absent"
ReachedFailure ==
    /\ phase = "recover" /\ attempts = 2 /\ successes = 1
    /\ firstPublication = PostgresAmbiguityFirstRow /\ currentFixture = MajorAmbiguousFixture
    /\ outcome = "rejected" /\ error = "AmbiguousEngineVersion"
    /\ PublicationCleared
ReachedRecovery ==
    /\ phase = "done" /\ attempts = 3 /\ successes = 2 /\ recoveryCase = "major-ambiguity"
    /\ PostgresAmbiguityRecoveryResult
MajorAmbiguityRecoveryStep ==
    (phase = "recover" /\ phase' = "done") => (ReachedFailure <=> ReachedRecovery')
MajorAmbiguityRecoveryFollowsRejection == [][MajorAmbiguityRecoveryStep]_vars
ReachedEdge ==
    /\ phase = "repeat" /\ attempts = 1 /\ successes = 1
    /\ firstPublication = EdgeRow /\ currentFixture.input = EdgeRow
    /\ outcome = "accepted" /\ error = "none" /\ published = EdgeRow
    /\ calendarTarget = [engine |-> "postgres", version |-> <<"13", "23-rds", "20260819">>,
                          kind |-> "ExtendedSupportEnd", date |-> D20280331,
                          sourceId |-> "rds:postgres:13.23-rds.20260819:extended-support-end"]
    /\ StandardMilestone = "absent" /\ ExtendedMilestone = "2028-03-31"
ReachedPostgresRdsSuffix ==
    /\ phase = "recover" /\ attempts = 3 /\ successes = 2
    /\ firstPublication = PostgresRdsPatchRow
    /\ currentFixture = PostgresRdsInvalidMonthFixture
    /\ outcome = "rejected" /\ error = "InvalidEngineVersion"
    /\ published = NoRow /\ calendarTarget = NoCalendarTarget /\ milestones = NoMilestones
    /\ firstPublication.engine = "postgres"
    /\ firstPublication.parts = <<"11", "22-RDS", "20240208", "R2">>
    /\ firstPublication.kind = "ExtendedSupportEnd"
    /\ firstPublication.date = D20311005
NotReachedPostgresRdsSuffix == ~ReachedPostgresRdsSuffix
ReachedOracleMrpSuffix ==
    /\ phase = "recover" /\ attempts = 3 /\ successes = 2
    /\ firstPublication = OracleMrpRow
    /\ currentFixture = OracleMrpInvalidMonthFixture
    /\ firstPublication.parts = <<"19", "0", "0", "0", "ru-2026-10", "mrp-2026-11", "r1">>
    /\ firstPublication.date = D20311005
    /\ outcome = "rejected" /\ error = "InvalidEngineVersion"
    /\ published = NoRow /\ calendarTarget = NoCalendarTarget /\ milestones = NoMilestones
    /\ firstPublication.engine = "oracle-ee"
    /\ firstPublication.kind = "ExtendedSupportEnd"
NotReachedOracleMrpSuffix == ~ReachedOracleMrpSuffix
PostgresRRevisionGrammar ==
    /\ KeyAdmitted("postgres", <<"18", "4-R2">>)
    /\ KeyAdmitted("postgres", <<"18", "4-R4">>)
    /\ KeyAdmitted("postgres", <<"18", "0", "42-R27">>)
    /\ ~KeyAdmitted("postgres", <<"18", "0", "042-R27">>)
    /\ ~KeyAdmitted("postgres", <<"18", "4-R2-extra">>)
    /\ KeyLen(PostgresRevisionAtCapRow.parts) = MaxCalendarKeyBytes
    /\ ErrorFor(PostgresRevisionAtCapRow) = "none"
    /\ KeyLen(PostgresRevisionOverCapFixture.input.parts) = MaxCalendarKeyBytes + 1
    /\ PostgresRRevisionForm(PostgresRevisionOverCapFixture.input.parts)
    /\ ErrorFor(PostgresRevisionOverCapFixture.input) = "InvalidEngineVersion"
    /\ KeyAdmitted("postgres", <<"11", "22-RDS", "20240208">>)
    /\ KeyAdmitted("postgres", <<"11", "22-RDS", "20240208", "R2">>)
    /\ KeyAdmitted("postgres", <<"11", "22-rds", "20240208", "R2">>)
    /\ KeyAdmitted("postgres", <<"11", "22-RDS", "20240208", "R10">>)
    /\ ~KeyAdmitted("postgres", <<"11", "22-RDS", "20261319">>)
    /\ ~KeyAdmitted("postgres", <<"11", "22-RDS", "20260230">>)
    /\ ~KeyAdmitted("postgres", <<"11", "22-RDS", "00000208">>)
    /\ KeyAdmitted("postgres", <<"11", "22-RDS", "20240229", "R2">>)
    /\ ~KeyAdmitted("postgres", <<"11", "22-RDS", "20240208", "R0">>)
    /\ ~KeyAdmitted("postgres", <<"11", "22-RDS", "20240208", "R02">>)
    /\ KeyAdmitted("postgres", <<"18", "4-R10">>)
    /\ KeyAdmitted("postgres", <<"17", "2", "4-R2">>)
    /\ KeyAdmitted("postgres", <<"17", "2", "4-R3">>)
    /\ ~KeyAdmitted("postgres", <<"17", "2", "4-R02">>)
    /\ ~KeyAdmitted("postgres", <<"18", "4-r2">>)
    /\ ~KeyAdmitted("postgres", <<"18", "4-R">>)
    /\ ~KeyAdmitted("postgres", <<"18", "4-Rx">>)
    /\ ~KeyAdmitted("postgres", <<"18", "04-R2">>)
    /\ ~KeyAdmitted("postgres", <<"18", "4-R2x">>)
    /\ ~KeyAdmitted("postgres", <<"18", "4-R2", "0">>)
    /\ ~KeyAdmitted("postgres", <<"18", "4-R0">>)
    /\ ~KeyAdmitted("postgres", <<"18", "4-R02">>)
    /\ ErrorFor(PostgresR2Row) = "none"
    /\ PostgresR2Row.engine = "postgres"
    /\ ErrorFor(PostgresRThreePartRow) = "none"
    /\ ErrorFor(PostgresRThreePartR3Row) = "none"
    /\ ErrorFor(PostgresRThreePartR02Fixture.input) = "InvalidEngineVersion"
    /\ PostgresRThreePartRow.engine = "postgres"
    /\ PostgresRThreePartRow.parts = <<"17", "2", "4-R2">>
    /\ PostgresRThreePartRow.kind = "StandardSupportEnd"
    /\ PostgresRThreePartRow.date = D20310405
    /\ PostgresRThreePartR3Row.engine = "postgres"
    /\ PostgresRThreePartR3Row.parts = <<"17", "2", "4-R3">>
    /\ PostgresRThreePartR3Row.kind = "StandardSupportEnd"
    /\ PostgresRThreePartR3Row.date = D20310405
    /\ PostgresRThreePartR02Fixture.input.parts = <<"17", "2", "4-R02">>
    /\ CalendarTarget(PostgresRThreePartRow) =
        [engine |-> "postgres", version |-> <<"17", "2", "4-R2">>, kind |-> "StandardSupportEnd",
         date |-> D20310405, sourceId |-> "rds:postgres:17.2.4:standard"]
    /\ CalendarTarget(PostgresRThreePartR3Row) =
        [engine |-> "postgres", version |-> <<"17", "2", "4-R3">>, kind |-> "StandardSupportEnd",
         date |-> D20310405, sourceId |-> "rds:postgres:17.2.4:standard"]
    /\ CalendarTarget(PostgresRThreePartRow) # CalendarTarget(PostgresRThreePartR3Row)
    /\ PostgresR2Row.parts = <<"18", "4-R2">>
    /\ PostgresR2Row.kind = "StandardSupportEnd"
    /\ PostgresR2Row.date = D20300228
    /\ PostgresR2Row.parts # <<"18", "4">>
    /\ PostgresR2Row.parts # <<"18", "4", "0">>
    /\ ErrorFor(PostgresR2LowercaseFixture.input) = "InvalidEngineVersion"
    /\ ErrorFor(PostgresR2MissingDigitsFixture.input) = "InvalidEngineVersion"
    /\ ErrorFor(PostgresRThreePartLowercaseFixture.input) = "InvalidEngineVersion"
    /\ ErrorFor(PostgresR2LowercaseFixture.input) = "InvalidEngineVersion"
    /\ ErrorFor(PostgresR2MissingDigitsFixture.input) = "InvalidEngineVersion"
    /\ ErrorFor(PostgresR2NonnumericFixture.input) = "InvalidEngineVersion"
    /\ ErrorFor(PostgresR2LeadingZeroMinorFixture.input) = "InvalidEngineVersion"
    /\ ErrorFor(PostgresR2TrailingFixture.input) = "InvalidEngineVersion"
    /\ ErrorFor(PostgresR2ExtraPartFixture.input) = "InvalidEngineVersion"
    /\ ErrorFor(PostgresRZeroFixture.input) = "InvalidEngineVersion"
    /\ ErrorFor(PostgresRLeadingZeroFixture.input) = "InvalidEngineVersion"
ReachedOracle21LeadingZeroRejection ==
    /\ phase = "recover" /\ attempts = 3 /\ successes = 2
    /\ firstPublication = OracleMajor21Row
    /\ currentFixture = OracleMajorLeadingZeroFixture
    /\ outcome = "rejected" /\ error = "InvalidEngineVersion"
    /\ published = NoRow /\ calendarTarget = NoCalendarTarget /\ milestones = NoMilestones
    /\ firstPublication.engine = "oracle-ee"
    /\ firstPublication.parts = <<"21">>
    /\ firstPublication.kind = "ExtendedSupportEnd"
    /\ firstPublication.date = D20311005
    /\ currentFixture.input.engine = "oracle-ee"
    /\ currentFixture.input.parts = <<"021">>
    /\ currentFixture.input.kind = "ExtendedSupportEnd"
    /\ currentFixture.input.date = D20310405
    /\ currentFixture.input.source = SrcSmall
NotReachedOracle21LeadingZeroRejection == ~ReachedOracle21LeadingZeroRejection
ReachedPostgresR02Rejection ==
    /\ phase = "recover" /\ attempts = 3 /\ successes = 2
    /\ firstPublication = PostgresRThreePartRow
    /\ currentFixture = PostgresRThreePartR02Fixture
    /\ outcome = "rejected" /\ error = "InvalidEngineVersion"
    /\ published = NoRow /\ calendarTarget = NoCalendarTarget /\ milestones = NoMilestones
    /\ firstPublication.engine = "postgres"
    /\ firstPublication.parts = <<"17", "2", "4-R2">>
    /\ firstPublication.kind = "StandardSupportEnd"
    /\ firstPublication.date = D20310405
    /\ currentFixture.input.engine = "postgres"
    /\ currentFixture.input.parts = <<"17", "2", "4-R02">>
    /\ currentFixture.input.kind = "StandardSupportEnd"
    /\ currentFixture.input.date = D20310405
    /\ currentFixture.input.source = SrcPostgresRRevision
NotReachedPostgresR02Rejection == ~ReachedPostgresR02Rejection
ReachedPostgresR3Recovery ==
    /\ phase = "done" /\ attempts = 4 /\ successes = 3 /\ recoveryCase = "postgres-r02"
    /\ PostgresR3RecoveryResult
NotReachedPostgresR3Recovery == ~ReachedPostgresR3Recovery
PostgresR3RecoveryStep ==
    (phase = "recover" /\ phase' = "done") =>
        (ReachedPostgresR02Rejection <=> ReachedPostgresR3Recovery')
PostgresR3RecoveryFollowsRejection == [][PostgresR3RecoveryStep]_vars
AuroraMysql84RecoveryStep ==
    (phase = "recover" /\ phase' = "done") =>
        (ReachedAuroraMysql84MalformedRejection <=> ReachedAuroraMysql84Recovery')
AuroraMysql84RecoveryFollowsRejection == [][AuroraMysql84RecoveryStep]_vars
ReachedPostgresR2Rejection ==
    /\ phase = "recover" /\ attempts = 3 /\ successes = 2
    /\ firstPublication = PostgresR2Row /\ currentFixture = PostgresR2LowercaseFixture
    /\ currentFixture.input.engine = "postgres"
    /\ currentFixture.input.parts = <<"18", "4-r2">>
    /\ outcome = "rejected" /\ error = "InvalidEngineVersion"
    /\ published = NoRow /\ calendarTarget = NoCalendarTarget /\ milestones = NoMilestones
    /\ firstPublication.engine = "postgres"
    /\ firstPublication.parts = <<"18", "4-R2">>
    /\ firstPublication.kind = "StandardSupportEnd"
    /\ firstPublication.date = D20300228
NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedRecovery == ~ReachedRecovery
NotReachedEdge == ~ReachedEdge
NotReachedPostgresR2Rejection == ~ReachedPostgresR2Rejection

====
