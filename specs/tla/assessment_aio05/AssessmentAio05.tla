---- MODULE AssessmentAio05 ----
EXTENDS Naturals, Sequences

MaxSourceBytes == 4096
MaxKeyBytes == 256
MaxEngineIdBytes == 128

IsLeapYear(y) == y % 4 = 0 /\ (y % 100 # 0 \/ y % 400 = 0)
DaysInMonth(y, m) ==
    IF m \in {1, 3, 5, 7, 8, 10, 12} THEN 31
    ELSE IF m \in {4, 6, 9, 11} THEN 30
    ELSE IF m = 2 THEN IF IsLeapYear(y) THEN 29 ELSE 28
    ELSE 0
DateOk(date) ==
    /\ date.shaped
    /\ date.m \in 1..12
    /\ date.d >= 1
    /\ date.d <= DaysInMonth(date.y, date.m)

D20000229 == [text |-> "2000-02-29", shaped |-> TRUE, y |-> 2000, m |-> 2, d |-> 29]
D20260228 == [text |-> "2026-02-28", shaped |-> TRUE, y |-> 2026, m |-> 2, d |-> 28]
D20261031 == [text |-> "2026-10-31", shaped |-> TRUE, y |-> 2026, m |-> 10, d |-> 31]
D20261130 == [text |-> "2026-11-30", shaped |-> TRUE, y |-> 2026, m |-> 11, d |-> 30]
D20261231 == [text |-> "2026-12-31", shaped |-> TRUE, y |-> 2026, m |-> 12, d |-> 31]
D20270731 == [text |-> "2027-07-31", shaped |-> TRUE, y |-> 2027, m |-> 7, d |-> 31]
D20271231 == [text |-> "2027-12-31", shaped |-> TRUE, y |-> 2027, m |-> 12, d |-> 31]
D20280331 == [text |-> "2028-03-31", shaped |-> TRUE, y |-> 2028, m |-> 3, d |-> 31]
D20300228 == [text |-> "2030-02-28", shaped |-> TRUE, y |-> 2030, m |-> 2, d |-> 28]
D20310405 == [text |-> "2031-04-05", shaped |-> TRUE, y |-> 2031, m |-> 4, d |-> 5]
D20311005 == [text |-> "2031-10-05", shaped |-> TRUE, y |-> 2031, m |-> 10, d |-> 5]
D20320229 == [text |-> "2032-02-29", shaped |-> TRUE, y |-> 2032, m |-> 2, d |-> 29]
D21000229 == [text |-> "2100-02-29", shaped |-> TRUE, y |-> 2100, m |-> 2, d |-> 29]
D20310229 == [text |-> "2031-02-29", shaped |-> TRUE, y |-> 2031, m |-> 2, d |-> 29]
D20310230 == [text |-> "2031-02-30", shaped |-> TRUE, y |-> 2031, m |-> 2, d |-> 30]
D20310010 == [text |-> "2031-00-10", shaped |-> TRUE, y |-> 2031, m |-> 0, d |-> 10]
D20311301 == [text |-> "2031-13-01", shaped |-> TRUE, y |-> 2031, m |-> 13, d |-> 1]
D20310431 == [text |-> "2031-04-31", shaped |-> TRUE, y |-> 2031, m |-> 4, d |-> 31]
D20310405SHORT == [text |-> "2031-4-05", shaped |-> FALSE, y |-> 2031, m |-> 4, d |-> 5]
NoDate == [text |-> "none", shaped |-> FALSE, y |-> 0, m |-> 0, d |-> 0]
DateFixtures == {D20000229, D20260228, D20261031, D20261130, D20261231, D20270731, D20271231,
                 D20280331, D20300228, D20310405, D20311005, D20320229, D21000229, D20310229,
                 D20310230, D20310010, D20311301, D20310431, D20310405SHORT, NoDate}

SrcEmpty == [bytes |-> 0, chars |-> 0]
SrcSmall == [bytes |-> 12, chars |-> 12]
SrcNearCap == [bytes |-> 4095, chars |-> 4095]
SrcAtCapAscii == [bytes |-> 4096, chars |-> 4096]
SrcAtCapMultibyte == [bytes |-> 4096, chars |-> 2048]
SrcOverCap == [bytes |-> 4097, chars |-> 4097]
SrcOverCapMultibyte == [bytes |-> 4098, chars |-> 2049]
SrcFixtures == {SrcEmpty, SrcSmall, SrcNearCap, SrcAtCapAscii, SrcAtCapMultibyte,
                SrcOverCap, SrcOverCapMultibyte}
SourceOk(source) == source.bytes > 0 /\ source.bytes <= MaxSourceBytes

OracleStampAtom(shape, yearDigits, monthDigits, month) ==
    [shape |-> shape, yearDigits |-> yearDigits, monthDigits |-> monthDigits,
     month |-> month, len |-> (IF shape = "oracle-ru" THEN 3 ELSE 4) + yearDigits + 1 + monthDigits]

\* Finite lexical classes model the grammar-relevant atoms, exact byte lengths,
\* and decision order of grammar.rs. OTHER values fail closed.
Part(p) ==
    CASE p \in {"0", "1", "2", "3", "4", "5", "6", "7", "8", "9"} -> [shape |-> "num", len |-> 1]
      [] p \in {"10", "11", "12", "13", "15", "16", "17", "19", "23", "28", "46"} -> [shape |-> "num", len |-> 2]
      [] p \in {"4073", "4095"} -> [shape |-> "num", len |-> 4]
      [] p = "BigNum" -> [shape |-> "num", len |-> 250]
      [] p = "HugeNum" -> [shape |-> "num", len |-> 251]
      [] p = "23-rds" -> [shape |-> "revision", len |-> 6]
      [] p = "46-RDS" -> [shape |-> "mysql-rds-release", len |-> 6]
      [] p = "44-RDS" -> [shape |-> "mysql-rds-release", len |-> 6]
      [] p = "46-rds" -> [shape |-> "reject", len |-> 6]
      [] p = "R5" -> [shape |-> "mysql-revision", len |-> 2]
      [] p = "R2" -> [shape |-> "mysql-revision", len |-> 2]
      [] p = "r5" -> [shape |-> "reject", len |-> 2]
      [] p = "r2" -> [shape |-> "reject", len |-> 2]
      [] p = "20240208" -> [shape |-> "stamp", len |-> 8]
      [] p = "mysql_aurora" -> [shape |-> "aurora-marker", len |-> 12]
      [] p = "20260819" -> [shape |-> "stamp", len |-> 8]
      [] p = "20261319" -> [shape |-> "stamp", len |-> 8]
      [] p = "20260624" -> [shape |-> "stamp", len |-> 8]
      [] p = "20261202" -> [shape |-> "stamp", len |-> 8]
      [] p = "202612020" -> [shape |-> "stamp-long", len |-> 9]
      [] p = "2026081" -> [shape |-> "stamp-short", len |-> 7]
      [] p \in {"00", "04", "08"} -> [shape |-> "leading-zero", len |-> 2]
      [] p \in {"004", "016"} -> [shape |-> "leading-zero", len |-> 3]
      [] p = "v" -> [shape |-> "v-tag", len |-> 1]
      [] p = "v1" -> [shape |-> "v-tag", len |-> 2]
      [] p = "v20" -> [shape |-> "v-tag", len |-> 3]
      [] p = "V1" -> [shape |-> "reject", len |-> 2]
      [] p = "r" -> [shape |-> "r-tag", len |-> 1]
      [] p = "r1" -> [shape |-> "r-tag", len |-> 2]
      [] p = "sb" -> [shape |-> "sb-tag", len |-> 2]
      [] p = "sb00000000" -> [shape |-> "sb-tag", len |-> 10]
      [] p = "ru-2024-04" -> OracleStampAtom("oracle-ru", 4, 2, 4)
      [] p = "rur-2024-04" -> OracleStampAtom("oracle-rur", 4, 2, 4)
      [] p = "ru-2024-13" -> OracleStampAtom("oracle-ru", 4, 2, 13)
      [] p = "rur-2024-00" -> OracleStampAtom("oracle-rur", 4, 2, 0)
      [] p = "ru-24-04" -> OracleStampAtom("oracle-ru", 2, 2, 4)
      [] p = "ru-2024-4" -> OracleStampAtom("oracle-ru", 4, 1, 4)
      [] p = "11-limitless" -> [shape |-> "limitless", len |-> 12]
      [] p = "2-limitless" -> [shape |-> "limitless", len |-> 11]
      [] p = "11-Limitless" -> [shape |-> "reject", len |-> 12]
      [] p = "11-limitless-extra" -> [shape |-> "reject", len |-> 18]
      [] p = "" -> [shape |-> "empty", len |-> 0]
      [] p = "x" -> [shape |-> "ambiguous", len |-> 1]
      [] p = "X" -> [shape |-> "ambiguous", len |-> 1]
      [] p = "*" -> [shape |-> "ambiguous", len |-> 1]
      [] p = "any" -> [shape |-> "ambiguous", len |-> 3]
      [] p = "AnY" -> [shape |-> "ambiguous", len |-> 3]
      [] p = "two" -> [shape |-> "noncanonical", len |-> 3]
      [] p = "extra" -> [shape |-> "reject", len |-> 5]
      [] p = "none" -> [shape |-> "reject", len |-> 0]
      [] OTHER -> [shape |-> "reject", len |-> 0]
PartTexts == {"17", "13", "10", "28", "46", "0", "1", "2", "3", "4", "5", "6", "7", "8", "9",
              "11", "12", "15", "16", "19", "23", "4073", "4095",
              "BigNum", "HugeNum", "23-rds", "46-RDS", "46-rds", "mysql_aurora",
              "20260819", "20261319", "20260624", "20261202", "202612020", "2026081",
              "20240208", "44-RDS", "R5", "R2", "r5", "r2", "004", "016", "00", "08", "04",
              "v", "v1", "v20", "V1", "r", "r1", "sb", "sb00000000",
              "ru-2024-04", "rur-2024-04", "ru-2024-13", "rur-2024-00", "ru-24-04", "ru-2024-4",
              "11-limitless", "2-limitless", "11-Limitless", "11-limitless-extra", "", "x", "X", "*",
              "any", "AnY", "two", "extra", "none"}
IsCanonical(part) == Part(part).shape \in {"num", "stamp", "stamp-short", "stamp-long"}
IsNumeric(part) == IsCanonical(part) \/ Part(part).shape = "leading-zero"
IsRevision(part) == Part(part).shape = "revision"
IsMysqlRevision(part) == Part(part).shape = "mysql-revision"
IsMysqlRdsRelease(part) == Part(part).shape = "mysql-rds-release"
IsAuroraMarker(part) == Part(part).shape = "aurora-marker"
IsLimitless(part) == Part(part).shape = "limitless"
IsPaddedMinor(part) == Part(part).shape = "leading-zero" /\ Part(part).len = 2 /\ part # "00"
IsStamp(part) == Part(part).shape = "stamp"
IsAmbiguous(part) == Part(part).shape = "ambiguous"
AnyAmbiguous(parts) == \E i \in 1..Len(parts) : IsAmbiguous(parts[i])
CanonicalPrefix(parts, count) == \A i \in 1..count : IsCanonical(parts[i])
NumericPrefix(parts, count) == \A i \in 1..count : IsNumeric(parts[i])
AllCanonical(parts) == CanonicalPrefix(parts, Len(parts))
RECURSIVE KeyLen(_)
KeyLen(parts) ==
    IF Len(parts) = 0 THEN 0
    ELSE IF Len(parts) = 1 THEN Part(parts[1]).len
    ELSE Part(parts[Len(parts)]).len + 1 + KeyLen(SubSeq(parts, 1, Len(parts) - 1))

RevisionForm(parts) ==
    \/ (/\ Len(parts) = 3 /\ IsCanonical(parts[1])
        /\ IsRevision(parts[2]) /\ IsStamp(parts[3]))
    \/ (/\ Len(parts) = 4 /\ IsCanonical(parts[1]) /\ IsCanonical(parts[2])
        /\ IsRevision(parts[3]) /\ IsStamp(parts[4]))
PostgresVersionError(parts) ==
    IF RevisionForm(parts) THEN "none"
    ELSE IF Len(parts) \in 1..3 /\ AllCanonical(parts) THEN "none"
    ELSE "InvalidEngineVersion"
DottedVersionError(parts, min, max) ==
    IF Len(parts) \in min..max /\ AllCanonical(parts) THEN "none"
    ELSE "InvalidEngineVersion"
MysqlRdsRevisionForm(parts) ==
    \/ (/\ Len(parts) = 4 /\ IsCanonical(parts[1]) /\ IsCanonical(parts[2])
        /\ IsMysqlRdsRelease(parts[3]) /\ IsStamp(parts[4]))
    \/ (/\ Len(parts) = 5 /\ IsCanonical(parts[1]) /\ IsCanonical(parts[2])
        /\ IsMysqlRdsRelease(parts[3]) /\ IsStamp(parts[4]) /\ IsMysqlRevision(parts[5]))
MysqlR5Form(parts) ==
    /\ Len(parts) = 4 /\ IsCanonical(parts[1]) /\ IsCanonical(parts[2])
    /\ IsCanonical(parts[3]) /\ IsMysqlRevision(parts[4])
MysqlVersionError(parts) ==
    IF MysqlRdsRevisionForm(parts) \/ MysqlR5Form(parts) THEN "none"
    ELSE DottedVersionError(parts, 2, 3)
AuroraMysqlVersionError(parts) ==
    IF Len(parts) = 1 /\ IsCanonical(parts[1]) THEN "none"
    ELSE IF Len(parts) = 2 /\ IsCanonical(parts[1])
         /\ (IsCanonical(parts[2]) \/ IsPaddedMinor(parts[2])) THEN "none"
    ELSE IF Len(parts) = 3 /\ IsCanonical(parts[1])
         /\ (IsCanonical(parts[2]) \/ IsPaddedMinor(parts[2]))
         /\ IsCanonical(parts[3]) THEN "none"
    ELSE IF Len(parts) = 6 /\ IsCanonical(parts[1]) /\ IsCanonical(parts[2])
         /\ IsAuroraMarker(parts[3]) /\ IsCanonical(parts[4])
         /\ (IsCanonical(parts[5]) \/ IsPaddedMinor(parts[5])) /\ IsCanonical(parts[6]) THEN "none"
    ELSE "InvalidEngineVersion"
AuroraPostgresVersionError(parts) ==
    IF Len(parts) = 2 /\ IsCanonical(parts[1]) /\ IsLimitless(parts[2]) THEN "none"
    ELSE DottedVersionError(parts, 1, 3)

HasTagDigits(part, shape, tagBytes) ==
    LET atom == Part(part) IN atom.shape = shape /\ atom.len > tagBytes
IsOracleStamp(part, shape) ==
    LET atom == Part(part) IN
        IF atom.shape = shape THEN
            atom.yearDigits = 4 /\ atom.monthDigits = 2 /\ atom.month \in 1..12
        ELSE FALSE
OracleForm(parts) ==
    IF Len(parts) \in {4, 5, 7} THEN
        /\ CanonicalPrefix(parts, 4)
        /\ CASE Len(parts) = 4 -> TRUE
             [] Len(parts) = 5 -> HasTagDigits(parts[5], "v-tag", 1)
             [] OTHER -> /\ IsOracleStamp(parts[5], "oracle-ru")
                         /\ IsOracleStamp(parts[6], "oracle-rur")
                         /\ HasTagDigits(parts[7], "r-tag", 1)
    ELSE FALSE
SqlServerForm(parts) ==
    CASE Len(parts) = 2 ->
            /\ IsCanonical(parts[1]) /\ IsNumeric(parts[2]) /\ Part(parts[2]).len = 2
      [] Len(parts) \in {4, 5} ->
            /\ NumericPrefix(parts, 4)
            /\ IF Len(parts) = 5 THEN HasTagDigits(parts[5], "v-tag", 1) ELSE TRUE
      [] OTHER -> FALSE
Db2Form(parts) ==
    CASE Len(parts) = 2 -> AllCanonical(parts)
      [] Len(parts) \in {4, 6} ->
            /\ NumericPrefix(parts, 4)
            /\ IF Len(parts) = 6 THEN
                HasTagDigits(parts[5], "sb-tag", 2) /\ HasTagDigits(parts[6], "r-tag", 1)
               ELSE TRUE
      [] OTHER -> FALSE

OracleEngines == {"oracle", "oracle-ee", "oracle-ee-cdb", "oracle-se2", "oracle-se2-cdb",
                  "custom-oracle", "custom-oracle-ee", "custom-oracle-ee-cdb",
                  "custom-oracle-se2", "custom-oracle-se2-cdb"}
SqlServerEngines == {"sqlserver", "sqlserver-ee", "sqlserver-se", "sqlserver-ex", "sqlserver-web",
                     "sqlserver-dev-ee", "sqlserver-dev-se", "custom-sqlserver-ee",
                     "custom-sqlserver-se", "custom-sqlserver-web", "custom-sqlserver-dev"}
Db2Engines == {"db2", "db2-se", "db2-ae", "db2-ce"}

FallbackVersionError(parts) ==
    IF Len(parts) = 3 /\ AllCanonical(parts) THEN "none"
    ELSE IF Len(parts) = 2 /\ AllCanonical(parts) THEN "AmbiguousEngineVersion"
    ELSE "InvalidEngineVersion"
VersionErrorWithoutAmbiguity(engine, parts) ==
    IF engine = "postgres" THEN PostgresVersionError(parts)
    ELSE IF engine = "aurora-postgresql" THEN AuroraPostgresVersionError(parts)
    ELSE IF engine = "mysql" THEN MysqlVersionError(parts)
    ELSE IF engine = "mariadb" THEN DottedVersionError(parts, 2, 3)
    ELSE IF engine = "aurora-mysql" THEN AuroraMysqlVersionError(parts)
    ELSE IF engine \in OracleEngines THEN IF OracleForm(parts) THEN "none" ELSE "InvalidEngineVersion"
    ELSE IF engine \in SqlServerEngines THEN IF SqlServerForm(parts) THEN "none" ELSE "InvalidEngineVersion"
    ELSE IF engine \in Db2Engines THEN IF Db2Form(parts) THEN "none" ELSE "InvalidEngineVersion"
    ELSE FallbackVersionError(parts)
VersionErrorFor(engine, parts) ==
    IF KeyLen(parts) > MaxKeyBytes THEN "InvalidEngineVersion"
    ELSE IF AnyAmbiguous(parts) THEN "AmbiguousEngineVersion"
    ELSE VersionErrorWithoutAmbiguity(engine, parts)

ShortAdmittedEngineFixtures == OracleEngines \cup SqlServerEngines \cup Db2Engines
    \cup {"mysql", "postgres", "mariadb", "aurora-postgresql", "aurora-mysql",
          "testdb", "postgresql", "oracle-ee-extra", "sqlserver-ee-extra", "db2-se-extra"}
EngineIdAtCap == "a^128"
EngineIdOverCap == "a^129"
EngineBoundaryByteFixtures ==
    [engine \in {EngineIdAtCap, EngineIdOverCap} |->
        [i \in 1..(IF engine = EngineIdAtCap THEN 128 ELSE 129) |-> 97]]
EngineKeyByteAlphabet == (97..122) \cup (48..57) \cup {45}
EngineKeyBytesAdmitted(bytes) ==
    LET n == Len(bytes) IN
        IF n \in 1..MaxEngineIdBytes THEN
            /\ bytes[1] # 45 /\ bytes[n] # 45
            /\ \A i \in 1..n : bytes[i] \in EngineKeyByteAlphabet
        ELSE FALSE
FixtureEngineAdmitted(engine) ==
    IF engine \in DOMAIN EngineBoundaryByteFixtures THEN
        EngineKeyBytesAdmitted(EngineBoundaryByteFixtures[engine])
    ELSE engine \in ShortAdmittedEngineFixtures
EngineTexts == ShortAdmittedEngineFixtures \cup DOMAIN EngineBoundaryByteFixtures
    \cup {"MySQL", "mysql-", "", "none"}
SupportedKinds == {"StandardSupportEnd", "ExtendedSupportEnd"}
KindTexts == {"StandardSupportEnd", "ExtendedSupportEnd", "Deprecation", "Block", "none"}

Row(engine, parts, kind, date, source) ==
    [engine |-> engine, parts |-> parts, kind |-> kind, date |-> date, source |-> source]
KeyErrorFor(engine, parts) ==
    IF ~FixtureEngineAdmitted(engine) THEN "InvalidEngineId" ELSE VersionErrorFor(engine, parts)
KeyAdmitted(engine, parts) == KeyErrorFor(engine, parts) = "none"
ErrorFor(row) ==
    LET keyError == KeyErrorFor(row.engine, row.parts) IN
        IF keyError # "none" THEN keyError
        ELSE IF ~(row.kind \in SupportedKinds) THEN "UnsupportedMilestoneKind"
        ELSE IF ~DateOk(row.date) THEN "InvalidDate"
        ELSE IF row.source.bytes = 0 THEN "MissingSourceId"
        ELSE IF ~SourceOk(row.source) THEN "SourceIdTooLong"
        ELSE "none"
Fixture(input, expectedError) == [input |-> input, expectedError |-> expectedError]
NoRow == Row("none", <<"none">>, "none", NoDate, SrcEmpty)
NoFixture == Fixture(NoRow, "none")

HappyRow == Row("postgres", <<"17">>, "StandardSupportEnd", D20300228, SrcSmall)
AuroraPostgresMajorRow ==
    Row("aurora-postgresql", <<"13">>, "StandardSupportEnd", D20260228, SrcSmall)
AuroraPostgresDottedRow ==
    Row("aurora-postgresql", <<"17", "2">>, "StandardSupportEnd", D20300228, SrcSmall)
PostgresDottedRow ==
    Row("postgres", <<"17", "2", "0">>, "StandardSupportEnd", D20300228, SrcSmall)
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
MysqlR5Row ==
    Row("mysql", <<"8", "4", "13", "R5">>, "StandardSupportEnd", D20310405, SrcSmall)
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
        D20280331, SrcSmall)
PostgresRevisionRow ==
    Row("postgres", <<"17", "2", "23-rds", "20260819">>, "ExtendedSupportEnd",
        D20280331, SrcSmall)
LeapRow == Row("mysql", <<"8", "4">>, "StandardSupportEnd", D20320229, SrcSmall)
Leap400Row == Row("mysql", <<"8", "4">>, "StandardSupportEnd", D20000229, SrcSmall)
KeyNearCapRow == Row("postgres", <<"17", "BigNum">>, "StandardSupportEnd", D20300228, SrcSmall)
SourceNearCapRow == Row("postgres", <<"17", "2">>, "StandardSupportEnd", D20300228, SrcNearCap)
SourceAtCapRow == Row("postgres", <<"17", "2">>, "StandardSupportEnd", D20300228, SrcAtCapAscii)
SourceMultibyteRow == Row("postgres", <<"17", "2">>, "StandardSupportEnd", D20300228, SrcAtCapMultibyte)
SourceOverCapMultibyteRow == Row("postgres", <<"17", "2">>, "StandardSupportEnd", D20300228, SrcOverCapMultibyte)

EngineIdOverCapFixture ==
    Fixture([EngineIdAtCapRow EXCEPT !.engine = EngineIdOverCap], "InvalidEngineId")
UppercaseEngineFixture == Fixture(Row("MySQL", <<"8", "4">>, "StandardSupportEnd", D20310405, SrcSmall), "InvalidEngineId")
EmptyEngineFixture == Fixture(Row("", <<"17">>, "StandardSupportEnd", D20300228, SrcSmall), "InvalidEngineId")
HyphenEdgeEngineFixture == Fixture(Row("mysql-", <<"8", "4">>, "StandardSupportEnd", D20310405, SrcSmall), "InvalidEngineId")
UnknownEngineOnePartFixture == Fixture(Row("postgresql", <<"17">>, "StandardSupportEnd", D20300228, SrcSmall), "InvalidEngineVersion")
UnknownEngineTwoPartFixture == Fixture(Row("postgresql", <<"17", "2">>, "StandardSupportEnd", D20300228, SrcSmall), "AmbiguousEngineVersion")
AmbiguousXFixture == Fixture(Row("mysql", <<"8", "x">>, "StandardSupportEnd", D20310405, SrcSmall), "AmbiguousEngineVersion")
AmbiguousStarFixture == Fixture(Row("mysql", <<"8", "*">>, "StandardSupportEnd", D20310405, SrcSmall), "AmbiguousEngineVersion")
AmbiguousAnyFixture == Fixture(Row("mysql", <<"8", "AnY">>, "StandardSupportEnd", D20310405, SrcSmall), "AmbiguousEngineVersion")
MajorAmbiguousFixture == Fixture(Row("postgres", <<"17", "x">>, "StandardSupportEnd", D20300228, SrcSmall), "AmbiguousEngineVersion")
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
MysqlRdsTrailingPartFixture == Fixture(Row("mysql", <<"8", "0", "46-RDS", "20261202", "0">>, "ExtendedSupportEnd", D20271231, SrcSmall), "InvalidEngineVersion")
MysqlRdsWrongCaseFixture == Fixture(Row("mysql", <<"8", "0", "46-rds", "20261202">>, "ExtendedSupportEnd", D20271231, SrcSmall), "InvalidEngineVersion")
MysqlR5WrongCaseFixture == Fixture(Row("mysql", <<"8", "4", "13", "r5">>, "StandardSupportEnd", D20310405, SrcSmall), "InvalidEngineVersion")
MysqlR5TrailingFixture == Fixture(Row("mysql", <<"8", "4", "13", "R5", "extra">>, "StandardSupportEnd", D20310405, SrcSmall), "InvalidEngineVersion")
MysqlRdsR2WrongCaseFixture == Fixture(Row("mysql", <<"5", "7", "44-RDS", "20240208", "r2">>, "ExtendedSupportEnd", D20311005, SrcSmall), "InvalidEngineVersion")
MysqlRdsR2TrailingFixture == Fixture(Row("mysql", <<"5", "7", "44-RDS", "20240208", "R2", "extra">>, "ExtendedSupportEnd", D20311005, SrcSmall), "InvalidEngineVersion")
AuroraMysqlMalformedMinorFixture == Fixture(Row("aurora-mysql", <<"3", "004", "0">>, "StandardSupportEnd", D20310405, SrcSmall), "InvalidEngineVersion")
AuroraMysqlMissingPatchFixture == Fixture(Row("aurora-mysql", <<"3", "04", "0", "0">>, "StandardSupportEnd", D20261031, SrcSmall), "InvalidEngineVersion")
AuroraPostgresLimitlessCaseFixture == Fixture(Row("aurora-postgresql", <<"16", "11-Limitless">>, "StandardSupportEnd", D20260228, SrcSmall), "InvalidEngineVersion")
AuroraPostgresLimitlessTrailingFixture == Fixture(Row("aurora-postgresql", <<"16", "11-limitless-extra">>, "StandardSupportEnd", D20260228, SrcSmall), "InvalidEngineVersion")
AuroraPostgresLimitlessDottedFixture == Fixture(Row("aurora-postgresql", <<"16", "11", "2-limitless">>, "StandardSupportEnd", D20260228, SrcSmall), "InvalidEngineVersion")
AmbiguousAtCapFixture == Fixture(Row("postgres", <<"17", "HugeNum", "x">>, "StandardSupportEnd", D20300228, SrcSmall), "AmbiguousEngineVersion")
RevisionNoStampFixture == Fixture(Row("postgres", <<"13", "23-rds">>, "ExtendedSupportEnd", D20280331, SrcSmall), "InvalidEngineVersion")
RevisionShortStampFixture == Fixture(Row("postgres", <<"13", "23-rds", "2026081">>, "ExtendedSupportEnd", D20280331, SrcSmall), "InvalidEngineVersion")
RevisionTrailingPartFixture == Fixture(Row("postgres", <<"13", "23-rds", "20260819", "1">>, "ExtendedSupportEnd", D20280331, SrcSmall), "InvalidEngineVersion")
PostgresFourPlainFixture == Fixture(Row("postgres", <<"17", "2", "3", "4">>, "StandardSupportEnd", D20300228, SrcSmall), "InvalidEngineVersion")
KeyOverCapFixture == Fixture(Row("postgres", <<"17", "BigNum", "BigNum">>, "StandardSupportEnd", D20300228, SrcSmall), "InvalidEngineVersion")
KeyOverCapAmbiguousFixture == Fixture(Row("postgres", <<"17", "BigNum", "BigNum", "x">>, "StandardSupportEnd", D20300228, SrcSmall), "InvalidEngineVersion")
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
CommercialRows ==
    {CommercialRow("oracle-ee", <<"19", "0", "0", "0">>, D20310405),
     CommercialRow("oracle-ee", <<"19", "0", "0", "0", "ru-2024-04", "rur-2024-04", "r1">>, D20311005),
     CommercialRow("oracle-se2", <<"12", "1", "0", "2", "v20">>, D20311005),
     CommercialRow("custom-oracle-ee-cdb", <<"19", "0", "0", "0", "ru-2024-04", "rur-2024-04", "r1">>, D20311005),
     CommercialRow("sqlserver-se", <<"16", "00">>, D20310405),
     CommercialRow("sqlserver-se", <<"16", "00", "4095", "4">>, D20271231),
     CommercialRow("sqlserver-se", <<"16", "00", "4095", "4", "v1">>, D20311005),
     CommercialRow("custom-sqlserver-ee", <<"15", "00", "4073", "23", "v1">>, D20311005),
     CommercialRow("db2-se", <<"11", "5">>, D20310405),
     CommercialRow("db2-se", <<"11", "5", "9", "0">>, D20271231),
     CommercialRow("db2-se", <<"11", "5", "9", "0", "sb00000000", "r1">>, D20311005)}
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
     BadCommercialVersion("sqlserver-se", <<"16", "0">>),
     BadCommercialVersion("sqlserver-se", <<"16", "00", "">>),
     BadCommercialVersion("sqlserver-se", <<"16", "00", "4095", "4", "v">>),
     BadCommercialVersion("sqlserver-se", <<"16", "00", "4095", "4", "V1">>),
     BadCommercialVersion("custom-sqlserver-ee", <<"15", "00", "4073", "23", "v1", "1">>),
     BadCommercialVersion("db2-se", <<"11", "5", "9">>),
     BadCommercialVersion("db2-se", <<"11", "5", "9", "0", "sb00000000">>),
     BadCommercialVersion("db2-se", <<"11", "5", "9", "0", "sb", "r1">>),
     BadCommercialVersion("db2-se", <<"11", "5", "9", "0", "sb00000000", "r1", "extra">>),
     Fixture(CommercialRow("db2-se", <<"11", "5", "9", "0", "sb00000000", "r1", "x">>, D20311005),
             "AmbiguousEngineVersion")}

SuccessfulFixtures ==
    {Fixture(HappyRow, "none"), Fixture(AuroraPostgresMajorRow, "none"),
     Fixture(AuroraPostgresDottedRow, "none"), Fixture(PostgresDottedRow, "none"),
     Fixture(MysqlMajorRow, "none"), Fixture(MysqlPatchRow, "none"),
     Fixture(MysqlRds20260624Row, "none"), Fixture(MysqlRds20261202Row, "none"),
     Fixture(MysqlR5Row, "none"), Fixture(MysqlRdsR2Row, "none"),
     Fixture(AuroraMysqlMinorRow, "none"), Fixture(AuroraMysqlBarePatchRow, "none"),
     Fixture(AuroraPostgresLimitlessRow, "none"), Fixture(MariadbTrackRow, "none"),
     Fixture(MariadbPatchRow, "none"), Fixture(FallbackRow, "none"), Fixture(EdgeRow, "none"),
     Fixture(PostgresRevisionRow, "none"), Fixture(LeapRow, "none"), Fixture(Leap400Row, "none"),
     Fixture(KeyNearCapRow, "none"), Fixture(EngineIdAtCapRow, "none"), Fixture(SourceNearCapRow, "none"),
     Fixture(SourceAtCapRow, "none"), Fixture(SourceMultibyteRow, "none")}
    \cup {Fixture(row, "none") : row \in CommercialRows}
RejectionFixtures ==
    {EngineIdOverCapFixture, UppercaseEngineFixture, EmptyEngineFixture, HyphenEdgeEngineFixture,
     UnknownEngineOnePartFixture, UnknownEngineTwoPartFixture, AmbiguousXFixture,
     AmbiguousStarFixture, AmbiguousAnyFixture, MajorAmbiguousFixture,
     AmbiguousBeyondCountFixture, MalformedFixture, EmptyVersionFixture, LeadingZeroFixture,
     FourPartMysqlFixture, MajorOnlyMysqlFixture, AmbiguousAuroraPostgresFixture,
     OnePartMariadbFixture, FourPartMariadbFixture, MysqlRdsNoStampFixture,
     MysqlRdsShortStampFixture, MysqlRdsLongStampFixture, MysqlRdsTrailingPartFixture,
     MysqlRdsWrongCaseFixture, MysqlR5WrongCaseFixture, MysqlR5TrailingFixture,
     MysqlRdsR2WrongCaseFixture, MysqlRdsR2TrailingFixture, AuroraMysqlMalformedMinorFixture,
     AuroraPostgresLimitlessCaseFixture, AuroraPostgresLimitlessTrailingFixture,
     AuroraPostgresLimitlessDottedFixture, AuroraMysqlMissingPatchFixture, AmbiguousAtCapFixture,
     RevisionNoStampFixture, RevisionShortStampFixture, RevisionTrailingPartFixture,
     PostgresFourPlainFixture, KeyOverCapFixture, KeyOverCapAmbiguousFixture,
     UnsupportedKindFixture, DeprecationKindFixture, KindBeforeDateFixture, InvalidDateFixture,
     NonLeapDateFixture, CenturyLeapDateFixture, ZeroMonthDateFixture, Month13DateFixture,
     ShortDateFixture, April31DateFixture, MissingSourceFixture, OverCapSourceFixture,
     OverCapMultibyteFixture, DateBeforeSourceFixture}
    \cup CommercialRejections
Fixtures == SuccessfulFixtures \cup RejectionFixtures
Rows == {fixture.input : fixture \in Fixtures}
Errors == {"none", "InvalidEngineId", "AmbiguousEngineVersion", "InvalidEngineVersion",
           "UnsupportedMilestoneKind", "InvalidDate", "MissingSourceId", "SourceIdTooLong"}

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
    ELSE IF KeyLen(row.parts) > MaxKeyBytes THEN "InvalidEngineVersion"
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

VARIABLES phase, attempts, successes, currentFixture, outcome, error, published, firstPublication, milestones
vars == <<phase, attempts, successes, currentFixture, outcome, error, published, firstPublication, milestones>>
Init ==
    /\ phase = "first" /\ attempts = 0 /\ successes = 0
    /\ currentFixture = NoFixture /\ outcome = "none" /\ error = "none"
    /\ published = NoRow /\ firstPublication = NoRow /\ milestones = NoMilestones
Accept(fixture, nextPhase) ==
    /\ currentFixture' = fixture /\ outcome' = "accepted" /\ error' = "none"
    /\ published' = fixture.input
    /\ milestones' = IF fixture.input.kind = "StandardSupportEnd"
        THEN [NoMilestones EXCEPT !.standard = fixture.input.date.text]
        ELSE [NoMilestones EXCEPT !.extended = fixture.input.date.text]
    /\ firstPublication' = IF phase = "first" THEN fixture.input ELSE firstPublication
    /\ phase' = nextPhase /\ attempts' = attempts + 1 /\ successes' = successes + 1
FirstSuccess ==
    /\ phase = "first"
    /\ \E fixture \in SuccessfulFixtures : ErrorFor(fixture.input) = "none" /\ Accept(fixture, "repeat")
RepeatedSuccess ==
    /\ phase = "repeat" /\ currentFixture \in SuccessfulFixtures
    /\ currentFixture.input = firstPublication /\ ErrorFor(currentFixture.input) = "none"
    /\ Accept(currentFixture, "adverse")
RejectedAttempt(fixture, decisionError) ==
    /\ currentFixture' = fixture /\ outcome' = "rejected" /\ error' = decisionError
    /\ published' = NoRow /\ firstPublication' = firstPublication /\ phase' = "done"
    /\ milestones' = NoMilestones /\ attempts' = attempts + 1 /\ successes' = successes
AdverseAttempt ==
    /\ phase = "adverse" /\ successes = 2
    /\ \E fixture \in RejectionFixtures :
        LET decisionError == ErrorFor(fixture.input) IN
            decisionError # "none" /\ RejectedAttempt(fixture, decisionError)
Terminal == /\ phase = "done" /\ UNCHANGED vars
Next == FirstSuccess \/ RepeatedSuccess \/ AdverseAttempt \/ Terminal
Spec == Init /\ [][Next]_vars /\ WF_vars(FirstSuccess) /\ WF_vars(RepeatedSuccess)
       /\ WF_vars(AdverseAttempt)
Termination == <>[](phase = "done")
RejectionClearsPublication ==
    [](outcome = "rejected" => [](published = NoRow /\ milestones = NoMilestones))

FixtureTypes ==
    \A fixture \in Fixtures :
        /\ fixture.input.engine \in EngineTexts
        /\ Len(fixture.input.parts) \in 1..8
        /\ \A i \in 1..Len(fixture.input.parts) : fixture.input.parts[i] \in PartTexts
        /\ fixture.input.kind \in KindTexts
        /\ fixture.input.date \in DateFixtures
        /\ fixture.input.source \in SrcFixtures
TypeOK ==
    /\ phase \in {"first", "repeat", "adverse", "done"}
    /\ attempts \in 0..3 /\ successes \in 0..2
    /\ currentFixture \in Fixtures \cup {NoFixture}
    /\ outcome \in {"none", "accepted", "rejected"} /\ error \in Errors
    /\ published \in Rows \cup {NoRow} /\ firstPublication \in Rows \cup {NoRow}
    /\ milestones \in [standard : MilestoneValues, extended : MilestoneValues]
    /\ FixtureTypes
OutcomeMatchesInput ==
    IF currentFixture = NoFixture THEN /\ outcome = "none" /\ error = "none"
    ELSE /\ error = ErrorFor(currentFixture.input) /\ error = currentFixture.expectedError
         /\ outcome = IF currentFixture.expectedError = "none" THEN "accepted" ELSE "rejected"
NoStalePublication ==
    IF outcome = "accepted" THEN published # NoRow /\ currentFixture # NoFixture
    ELSE IF outcome = "rejected" THEN
        /\ published = NoRow /\ currentFixture # NoFixture /\ error # "none"
        /\ ErrorFor(currentFixture.input) # "none"
    ELSE published = NoRow /\ currentFixture = NoFixture
NoStalePublicationAfterSuccess ==
    IF attempts = 3 /\ successes = 2 /\ outcome = "rejected" THEN
        /\ currentFixture \in RejectionFixtures /\ firstPublication # NoRow
        /\ \E fixture \in SuccessfulFixtures : firstPublication = fixture.input
        /\ published = NoRow /\ error # "none"
    ELSE TRUE
AcceptedExactRetention ==
    IF outcome = "accepted" THEN
        /\ currentFixture # NoFixture /\ published = currentFixture.input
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
PublicationIdentity == (published # NoRow) => published = firstPublication
RepeatPreservesResult ==
    IF phase \in {"repeat", "adverse"} THEN
        /\ currentFixture.input = firstPublication /\ published = firstPublication
        /\ error = "none" /\ OutcomeMatchesInput
    ELSE TRUE
FixtureDecisionsMatchExpectations ==
    \A fixture \in Fixtures : ErrorFor(fixture.input) = fixture.expectedError
CommercialBoundaryTable ==
    /\ KeyAdmitted("oracle", <<"19", "0", "0", "0">>)
    /\ KeyAdmitted("custom-oracle", <<"19", "0", "0", "0">>)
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
GrammarBoundaryTable ==
    /\ CommercialBoundaryTable
    /\ KeyErrorFor("aurora-mysql", <<"3", "00", "0">>) = "InvalidEngineVersion"
    /\ KeyAdmitted("postgres", <<"17">>)
    /\ KeyAdmitted("postgres", <<"17", "2">>)
    /\ KeyAdmitted("postgres", <<"17", "2", "0">>)
    /\ KeyAdmitted("postgres", <<"13", "23-rds", "20260819">>)
    /\ KeyAdmitted("postgres", <<"17", "2", "23-rds", "20260819">>)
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
    /\ KeyAdmitted("postgres", <<"13", "23-rds", "20261319">>)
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
    /\ KeyErrorFor("mysql", <<"8", "0", "46-RDS", "20261202", "0">>) = "InvalidEngineVersion"
    /\ KeyErrorFor("mysql", <<"8", "0", "46-rds", "20261202">>) = "InvalidEngineVersion"
    /\ KeyErrorFor("mariadb", <<"10">>) = "InvalidEngineVersion"
    /\ KeyErrorFor("mariadb", <<"10", "6", "28", "1">>) = "InvalidEngineVersion"
    /\ KeyErrorFor("testdb", <<"1", "2">>) = "AmbiguousEngineVersion"
    /\ KeyErrorFor("testdb", <<"1">>) = "InvalidEngineVersion"
    /\ KeyErrorFor("MySQL", <<"17">>) = "InvalidEngineId"
    /\ KeyErrorFor("mysql-", <<"8", "4">>) = "InvalidEngineId"
    /\ KeyErrorFor("", <<"17">>) = "InvalidEngineId"
    /\ KeyLen(<<"17", "BigNum">>) = 253 /\ KeyAdmitted("postgres", <<"17", "BigNum">>)
    /\ KeyLen(<<"17", "BigNum", "BigNum">>) > MaxKeyBytes
    /\ KeyErrorFor("postgres", <<"17", "BigNum", "BigNum">>) = "InvalidEngineVersion"
    /\ KeyLen(<<"17", "HugeNum", "x">>) = MaxKeyBytes
    /\ KeyErrorFor("postgres", <<"17", "HugeNum", "x">>) = "AmbiguousEngineVersion"
    /\ KeyLen(<<"17", "BigNum", "BigNum", "x">>) > MaxKeyBytes
    /\ KeyErrorFor("postgres", <<"17", "BigNum", "BigNum", "x">>) = "InvalidEngineVersion"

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

MysqlRdsStampGrammar ==
    /\ KeyAdmitted("mysql", <<"8", "0", "46-RDS", "20260624">>)
    /\ KeyAdmitted("mysql", <<"8", "4", "13", "R5">>)
    /\ KeyAdmitted("mysql", <<"5", "7", "44-RDS", "20240208", "R2">>)
    /\ ~KeyAdmitted("mysql", <<"8", "4", "13", "r5">>)
    /\ ~KeyAdmitted("mysql", <<"5", "7", "44-RDS", "20240208", "r2">>)
    /\ MysqlR5Row.engine = "mysql" /\ MysqlR5Row.parts = <<"8", "4", "13", "R5">>
    /\ MysqlR5Row.kind = "StandardSupportEnd" /\ MysqlR5Row.date = D20310405
    /\ MysqlRdsR2Row.engine = "mysql"
    /\ MysqlRdsR2Row.parts = <<"5", "7", "44-RDS", "20240208", "R2">>
    /\ MysqlRdsR2Row.kind = "ExtendedSupportEnd" /\ MysqlRdsR2Row.date = D20311005
    /\ KeyAdmitted("mysql", <<"8", "0", "46-RDS", "20261202">>)
    /\ KeyAdmitted("mysql", <<"8", "0", "46-rds", "20261202">>) = FALSE
    /\ KeyAdmitted("mysql", <<"8", "4", "13", "R5">>)
    /\ KeyAdmitted("mysql", <<"5", "7", "44-RDS", "20240208", "R2">>)
    /\ MysqlR5Row.engine = "mysql" /\ MysqlR5Row.parts = <<"8", "4", "13", "R5">>
    /\ MysqlR5Row.kind = "StandardSupportEnd" /\ MysqlR5Row.date = D20310405
    /\ MysqlRdsR2Row.engine = "mysql"
    /\ MysqlRdsR2Row.parts = <<"5", "7", "44-RDS", "20240208", "R2">>
    /\ MysqlRdsR2Row.kind = "ExtendedSupportEnd" /\ MysqlRdsR2Row.date = D20311005
    /\ KeyAdmitted("mysql", <<"8", "0", "46-RDS", "20260819">>)
    /\ MysqlRds20260624Row.parts = <<"8", "0", "46-RDS", "20260624">>
    /\ MysqlRds20261202Row.parts = <<"8", "0", "46-RDS", "20261202">>
    /\ MysqlRds20260624Row.kind = "ExtendedSupportEnd"
    /\ MysqlRds20261202Row.kind = "ExtendedSupportEnd"
    /\ MysqlRds20260624Row.date = D20270731
    /\ MysqlRds20261202Row.date = D20271231
    /\ KeyErrorFor("mysql", <<"8", "0", "46-RDS">>) = "InvalidEngineVersion"
    /\ KeyErrorFor("mysql", <<"8", "0", "46-RDS", "2026081">>) = "InvalidEngineVersion"
    /\ KeyErrorFor("mysql", <<"8", "0", "46-RDS", "202612020">>) = "InvalidEngineVersion"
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
    /\ (phase = "first" =>
        /\ attempts = 0 /\ successes = 0 /\ currentFixture = NoFixture
        /\ firstPublication = NoRow /\ published = NoRow /\ outcome = "none" /\ error = "none")
    /\ (phase = "repeat" =>
        /\ attempts = 1 /\ successes = 1 /\ firstPublication # NoRow
        /\ currentFixture.input = firstPublication /\ published = firstPublication
        /\ outcome = "accepted" /\ error = "none")
    /\ (phase = "adverse" =>
        /\ attempts = 2 /\ successes = 2 /\ firstPublication # NoRow
        /\ currentFixture.input = firstPublication /\ published = firstPublication
        /\ outcome = "accepted" /\ error = "none")
    /\ (phase = "done" =>
        /\ attempts = 3 /\ successes = 2 /\ firstPublication # NoRow
        /\ currentFixture \in RejectionFixtures /\ published = NoRow
        /\ outcome = "rejected" /\ error # "none")
RejectionIsFinal == (phase = "done") => /\ published = NoRow /\ \A row \in Rows : published # row
ReachedHappy ==
    /\ phase = "adverse" /\ attempts = 2 /\ successes = 2
    /\ firstPublication = HappyRow /\ currentFixture.input = HappyRow
    /\ published = HappyRow /\ published.engine = "postgres"
    /\ published.parts = <<"17">> /\ published.kind = "StandardSupportEnd"
    /\ published.date = D20300228
    /\ StandardMilestone = "2030-02-28" /\ ExtendedMilestone = "absent"
ReachedFailure ==
    /\ phase = "done" /\ attempts = 3 /\ successes = 2
    /\ firstPublication = HappyRow /\ currentFixture.input = MajorAmbiguousFixture.input
    /\ outcome = "rejected" /\ error = "AmbiguousEngineVersion"
    /\ published = NoRow /\ StandardMilestone = "absent" /\ ExtendedMilestone = "absent"
ReachedEdge ==
    /\ phase = "adverse" /\ attempts = 2 /\ successes = 2
    /\ firstPublication = EdgeRow /\ currentFixture.input = EdgeRow
    /\ published = EdgeRow /\ published.engine = "postgres"
    /\ published.parts = <<"13", "23-rds", "20260819">>
    /\ published.kind = "ExtendedSupportEnd" /\ published.date = D20280331
    /\ StandardMilestone = "absent" /\ ExtendedMilestone = "2028-03-31"
NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedEdge == ~ReachedEdge

====
