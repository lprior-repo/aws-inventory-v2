---- MODULE AssessmentAio05Grammar ----
EXTENDS Naturals, Sequences

MaxSourceBytes == 4096
MaxCalendarKeyBytes == 256
MaxEngineIdBytes == 128
MaxCevVersionBytes == 50
MaxCustomSqlServerCevVersionBytes == 50
MaxDeveloperSqlServerCevVersionBytes == 60
MaxSqlServerCevSuffixBytes == 50
IsDecimalDigits(text) ==
    Len(text) > 0 /\ \A i \in 1..Len(text) : SubSeq(text, i, i) \in {"0", "1", "2", "3", "4", "5", "6", "7", "8", "9"}
HasLeadingZero(text) == Len(text) > 1 /\ SubSeq(text, 1, 1) = "0"
IsDecimalMajor(text) == IsDecimalDigits(text) /\ ~HasLeadingZero(text)
IsPositiveDecimal(text) == IsDecimalMajor(text) /\ text # "0"
PositiveTaggedDecimal(part, tag) ==
    LET tagLen == Len(tag) IN
        IF Len(part) > tagLen /\ SubSeq(part, 1, tagLen) = tag THEN
            LET digits == SubSeq(part, tagLen + 1, Len(part)) IN
                IsDecimalMajor(digits) /\ digits # "0"
        ELSE FALSE
PositiveRdsRevision(part) == PositiveTaggedDecimal(part, "R")
RdsReleaseText(part, suffixes) ==
    IF Len(part) > 4 THEN
        LET suffix == SubSeq(part, Len(part) - 3, Len(part))
            release == SubSeq(part, 1, Len(part) - 4)
        IN suffix \in suffixes /\ IsDecimalMajor(release)
    ELSE FALSE
PostgresRRevisionText(part) ==
    IF Len(part) < 4 THEN FALSE
    ELSE \E dash \in 2..(Len(part) - 2) :
        /\ SubSeq(part, dash, dash) = "-"
        /\ IsDecimalMajor(SubSeq(part, 1, dash - 1))
        /\ PositiveRdsRevision(SubSeq(part, dash + 1, Len(part)))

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
D20240229 == [text |-> "2024-02-29", shaped |-> TRUE, y |-> 2024, m |-> 2, d |-> 29]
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
DateFixtures == {D20000229, D20240229, D20260228, D20261031, D20261130, D20261231, D20270731, D20271231,
                 D20280331, D20300228, D20310405, D20311005, D20320229, D21000229, D20310229,
                 D20310230, D20310010, D20311301, D20310431, D20310405SHORT, NoDate}

Source(id, bytes, chars) == [id |-> id, bytes |-> bytes, chars |-> chars]
AsciiSource(id) == Source(id, Len(id), Len(id))
SrcEmpty == AsciiSource("")
SrcSmall == AsciiSource("small-source")
SrcNearCap == Source("near-cap-ascii", 4095, 4095)
SrcAtCapAscii == Source("at-cap-ascii", 4096, 4096)
SrcAtCapMultibyte == Source("at-cap-multibyte", 4096, 2048)
SrcOverCap == Source("over-cap-ascii", 4097, 4097)
SrcOverCapMultibyte == Source("over-cap-multibyte", 4098, 2049)
SrcPostgresHappyReplay == AsciiSource("rds:postgres:17:standard")
SrcPostgresAmbiguity == AsciiSource("rds:postgres:17:consumer-replay")
SrcPostgresRRevision == AsciiSource("rds:postgres:17.2.4:standard")
SrcPostgresEdge == AsciiSource("rds:postgres:13.23-rds.20260819:extended-support-end")
SrcAuroraMysqlHotfix == AsciiSource("aurora:8.0")
SrcAuroraMysql84First == AsciiSource("rds:aurora-mysql:8.4.mysql_aurora.8.4.7:standard")
SrcAuroraMysql84Recovery == AsciiSource("rds:aurora-mysql:8.4.mysql_aurora.8.4.8:extended")
SrcAuroraMysql84BareHotfix == AsciiSource("rds:aurora-mysql:8.4.7.2:standard")
SrcFixtures == {SrcEmpty, SrcSmall, SrcNearCap, SrcAtCapAscii, SrcAtCapMultibyte,
                SrcOverCap, SrcOverCapMultibyte, SrcPostgresHappyReplay, SrcPostgresAmbiguity,
                SrcPostgresRRevision, SrcPostgresEdge, SrcAuroraMysqlHotfix,
                SrcAuroraMysql84First, SrcAuroraMysql84Recovery, SrcAuroraMysql84BareHotfix}
SourceOk(source) == source.bytes > 0 /\ source.bytes <= MaxSourceBytes

OracleStampAtom(shape, yearDigits, monthDigits, year, month) ==
    [shape |-> shape, yearDigits |-> yearDigits, monthDigits |-> monthDigits,
     year |-> year, month |-> month,
     len |-> (IF shape = "oracle-ru" THEN 3 ELSE 4) + yearDigits + 1 + monthDigits]
CompactStampAtom(year, month, day) ==
    [shape |-> "stamp", len |-> 8, year |-> year, month |-> month, day |-> day]
CompactStampDates ==
    {<<"20000229", 2000, 2, 29>>, <<"20240208", 2024, 2, 8>>, <<"20240229", 2024, 2, 29>>,
     <<"20260229", 2026, 2, 29>>, <<"20260230", 2026, 2, 30>>, <<"20260624", 2026, 6, 24>>,
     <<"20260819", 2026, 8, 19>>, <<"20261202", 2026, 12, 2>>, <<"20261319", 2026, 13, 19>>,
     <<"21000229", 2100, 2, 29>>}
CompactStampTexts == {stamp[1] : stamp \in CompactStampDates}
CompactStampAtoms ==
    [text \in CompactStampTexts |->
        LET stamp == CHOOSE entry \in CompactStampDates : entry[1] = text
        IN CompactStampAtom(stamp[2], stamp[3], stamp[4])]

LOCAL Decimal10 == "1234567890"
LOCAL Decimal50 == Decimal10 \o Decimal10 \o Decimal10 \o Decimal10 \o Decimal10
BigNum == Decimal50 \o Decimal50 \o Decimal50 \o Decimal50 \o Decimal50
HugeNum == BigNum \o "1"

\* Finite lexical classes model the grammar-relevant atoms, exact byte lengths,
\* and decision order of grammar.rs. OTHER values fail closed.
Part(p) ==
    CASE p \in CompactStampTexts -> CompactStampAtoms[p]
      [] p \notin CompactStampTexts /\ IsDecimalDigits(p) ->
           [shape |-> IF HasLeadingZero(p) THEN "leading-zero" ELSE "num", len |-> Len(p)]
      [] p = "mysql_aurora" -> [shape |-> "aurora-marker", len |-> 12]
      [] p = "v" -> [shape |-> "v-tag", len |-> 1]
      [] p = "v1" -> [shape |-> "v-tag", len |-> 2]
      [] p = "v20" -> [shape |-> "v-tag", len |-> 3]
      [] p = "V1" -> [shape |-> "reject", len |-> 2]
      [] p = "r" -> [shape |-> "r-tag", len |-> 1]
      [] Len(p) > 1 /\ SubSeq(p, 1, 1) = "r"
           /\ IsDecimalDigits(SubSeq(p, 2, Len(p))) -> [shape |-> "r-tag", len |-> Len(p)]
      [] p = "sb" -> [shape |-> "sb-tag", len |-> 2]
      [] p = "sb00000000" -> [shape |-> "sb-tag", len |-> 10]
      [] p = "ru-2024-04" -> OracleStampAtom("oracle-ru", 4, 2, 2024, 4)
      [] p = "ru-2024-05" -> OracleStampAtom("oracle-ru", 4, 2, 2024, 5)
      [] p = "ru-2024-13" -> OracleStampAtom("oracle-ru", 4, 2, 2024, 13)
      [] p = "rur-2024-04" -> OracleStampAtom("oracle-rur", 4, 2, 2024, 4)
      [] p = "rur-2024-05" -> OracleStampAtom("oracle-rur", 4, 2, 2024, 5)
      [] p = "ru-2026-10" -> OracleStampAtom("oracle-ru", 4, 2, 2026, 10)
      [] p = "ru-2026-13" -> OracleStampAtom("oracle-ru", 4, 2, 2026, 13)
      [] p = "mrp-2024-05" -> OracleStampAtom("oracle-mrp", 4, 2, 2024, 5)
      [] p = "mrp-2026-02" -> OracleStampAtom("oracle-mrp", 4, 2, 2026, 2)
      [] p = "mrp-2026-09" -> OracleStampAtom("oracle-mrp", 4, 2, 2026, 9)
      [] p = "mrp-2026-10" -> OracleStampAtom("oracle-mrp", 4, 2, 2026, 10)
      [] p = "mrp-2026-11" -> OracleStampAtom("oracle-mrp", 4, 2, 2026, 11)
      [] p = "mrp-2026-13" -> OracleStampAtom("oracle-mrp", 4, 2, 2026, 13)
      [] p = "mrp-2027-01" -> OracleStampAtom("oracle-mrp", 4, 2, 2027, 1)
      [] p = "rur-2026-10" -> OracleStampAtom("oracle-rur", 4, 2, 2026, 10)
      [] p = "rur-2024-00" -> OracleStampAtom("oracle-rur", 4, 2, 2024, 0)
      [] p = "ru-24-04" -> OracleStampAtom("oracle-ru", 2, 2, 2024, 4)
      [] p = "ru-2024-4" -> OracleStampAtom("oracle-ru", 4, 1, 2024, 4)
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
      [] OTHER -> [shape |-> "reject", len |-> Len(p)]
CevAtCapSuffix == "aaaaaaaaaa" \o "aaaaaaaaaa" \o "aaaaaaaaaa" \o "aaaaaaaaaa" \o "aaaaaaa"
CevOverCapSuffix == "aaaaaaaaaa" \o "aaaaaaaaaa" \o "aaaaaaaaaa" \o "aaaaaaaaaa" \o "aaaaaaaaaa" \o "a"
SqlServerCevBoundaryDigits == "0123456789" \o "0123456789" \o "0123456789"
SqlServerCevAtCapSuffix == SqlServerCevBoundaryDigits \o "0123456"
SqlServerCevOverCapSuffix == SqlServerCevAtCapSuffix \o "7"
SqlServerVTagAtCevCapSuffix == "v" \o SqlServerCevBoundaryDigits \o "012345"
SqlServerVTagOverCevCapSuffix == "v" \o SqlServerCevAtCapSuffix
SqlServerDeveloperCevAtCapSuffix == "abcdefghij" \o "klmnopqrst" \o "uvwxyzabcd" \o "efghijklmn" \o "opqrstu"
SqlServerDeveloperCevOverCapSuffix == SqlServerDeveloperCevAtCapSuffix \o "v"
SqlServerVTagOverDeveloperCevCapSuffix == "v" \o SqlServerCevBoundaryDigits \o "01234567890123456"
PartTexts == {"17", "13", "10", "28", "46", "0", "1", "2", "3", "4", "5", "6", "7", "8", "9",
              "11", "12", "15", "16", "18", "19", "21", "23", "4073", "4095", "4215", "4249",
              BigNum, HugeNum, "23-rds", "22-RDS", "22-rds", "23-RDS", "4-R1", "4-R2", "4-R3", "4-R10", "4-R100", "4-r2", "4-Rx",
              "4-R", "4-R0", "04-R2", "4-R2x", "4-R02", "4-R2-extra", "46-RDS", "46-rds", "mysql_aurora",
              "202612020", "2026081", "44-RDS", "R5", "R2", "R10", "R0", "R02",
              "mrp-2024-05", "mrp-2026-02", "mrp-2026-09", "mrp-2026-10", "mrp-2026-11", "mrp-2026-13", "mrp-2027-01",
              "spb-1", "spb-0", "spb-01", "spb-123",
              "r5", "r2", "r02", "004", "016", "00", "04", "05", "07", "08", "019", "021",
              "v", "v1", "v20", "V1", "r", "r1", "sb", "sb00000000",
              "10a", "10A",
              "ru-2024-04", "ru-2024-05", "rur-2024-04", "rur-2024-05", "ru-2024-13", "rur-2024-00",
              "ru-2026-10", "ru-2026-13", "rur-2026-10", "ru-24-04", "ru-2024-4",
              "11-limitless", "2-limitless", "11-Limitless", "11-limitless-extra", "", "x", "X", "*",
              "any", "AnY", "two", "extra", "bad", "77", "777", "none"} \cup CompactStampTexts
    \cup {"my_cev1", "my_cevtest", "cdb_cev1", "My_cev1", "release-2", CevAtCapSuffix, CevOverCapSuffix,
          "4075", "cev-dev-se-ss2025-cu8", SqlServerCevAtCapSuffix, SqlServerCevOverCapSuffix,
          SqlServerVTagAtCevCapSuffix, SqlServerVTagOverCevCapSuffix,
          SqlServerDeveloperCevAtCapSuffix, SqlServerDeveloperCevOverCapSuffix, SqlServerVTagOverDeveloperCevCapSuffix}
IsCanonical(part) == Part(part).shape \in {"num", "stamp"}
IsNumeric(part) == IsCanonical(part) \/ Part(part).shape = "leading-zero"
IsAuroraMarker(part) == Part(part).shape = "aurora-marker"
IsLimitless(part) == Part(part).shape = "limitless"
IsPaddedMinor(part) == Part(part).shape = "leading-zero" /\ Part(part).len = 2 /\ part # "00"
IsStamp(part) ==
    LET atom == Part(part) IN
        IF atom.shape = "stamp" THEN
            /\ atom.year > 0
            /\ atom.month \in 1..12
            /\ atom.day >= 1
            /\ atom.day <= DaysInMonth(atom.year, atom.month)
        ELSE FALSE
IsAmbiguous(part) == Part(part).shape = "ambiguous"
AnyAmbiguous(parts) == \E i \in 1..Len(parts) : IsAmbiguous(parts[i])
CanonicalPrefix(parts, count) == \A i \in 1..count : IsCanonical(parts[i])
NumericPrefix(parts, count) == \A i \in 1..count : IsNumeric(parts[i])
AllCanonical(parts) == CanonicalPrefix(parts, Len(parts))
RECURSIVE KeyLen(_)
KeyLen(parts) ==
    IF Len(parts) = 0 THEN 0
    ELSE IF Len(parts) = 1 THEN Len(parts[1])
    ELSE Len(parts[Len(parts)]) + 1 + KeyLen(SubSeq(parts, 1, Len(parts) - 1))

PostgresRRevisionForm(parts) ==
    IF Len(parts) \in {2, 3} THEN
        /\ CanonicalPrefix(parts, Len(parts) - 1)
        /\ PostgresRRevisionText(parts[Len(parts)])
    ELSE FALSE
PostgresRdsStampForm(parts) ==
    IF Len(parts) \in {3, 4} THEN
        /\ CanonicalPrefix(parts, Len(parts) - 2)
        /\ RdsReleaseText(parts[Len(parts) - 1], {"-RDS", "-rds"})
        /\ IsStamp(parts[Len(parts)])
    ELSE FALSE
PostgresRdsPatchForm(parts) ==
    IF Len(parts) \in {4, 5} THEN
        /\ CanonicalPrefix(parts, Len(parts) - 3)
        /\ RdsReleaseText(parts[Len(parts) - 2], {"-RDS", "-rds"})
        /\ IsStamp(parts[Len(parts) - 1])
        /\ PositiveRdsRevision(parts[Len(parts)])
    ELSE FALSE
PostgresVersionError(parts) ==
    IF PostgresRRevisionForm(parts) \/ PostgresRdsStampForm(parts)
       \/ PostgresRdsPatchForm(parts) THEN "none"
    ELSE IF Len(parts) \in 1..3 /\ AllCanonical(parts) THEN "none"
    ELSE "InvalidEngineVersion"
DottedVersionError(parts, min, max) ==
    IF Len(parts) \in min..max /\ AllCanonical(parts) THEN "none"
    ELSE "InvalidEngineVersion"
MysqlRdsRevisionForm(parts) ==
    IF Len(parts) \in {4, 5} THEN
        /\ CanonicalPrefix(parts, 2)
        /\ RdsReleaseText(parts[3], {"-RDS"})
        /\ IsStamp(parts[4])
        /\ IF Len(parts) = 5 THEN PositiveRdsRevision(parts[5]) ELSE TRUE
    ELSE FALSE
MysqlPatchRevisionForm(parts) ==
    /\ Len(parts) = 4 /\ IsCanonical(parts[1]) /\ IsCanonical(parts[2])
    /\ IsCanonical(parts[3]) /\ PositiveRdsRevision(parts[4])
MysqlVersionError(parts) ==
    IF MysqlRdsRevisionForm(parts) \/ MysqlPatchRevisionForm(parts) THEN "none"
    ELSE DottedVersionError(parts, 2, 3)
AuroraMysqlMinor(part) == IsCanonical(part) \/ IsPaddedMinor(part)
AuroraMysql57HotfixParts == <<"2", "12", "0", "1">>
AuroraMysqlHotfixParts == <<"3", "05", "0", "1">>
AuroraMysql84HotfixForm(parts) ==
    /\ Len(parts) = 4 /\ parts[1] = "8" /\ parts[2] = "4"
    /\ IsCanonical(parts[3]) /\ IsPositiveDecimal(parts[4])
AuroraMysqlPrefixedForm(parts) ==
    CASE Len(parts) = 6 ->
        /\ IsAuroraMarker(parts[3]) /\ IsCanonical(parts[6])
        /\ IF parts[1] = "5" /\ parts[2] = "7" THEN
                parts[4] = "2" /\ AuroraMysqlMinor(parts[5])
           ELSE IF parts[1] = "8" /\ parts[2] = "0" THEN
                parts[4] = "3" /\ AuroraMysqlMinor(parts[5])
           ELSE
                parts[1] = "8" /\ parts[2] = "4" /\ parts[4] = "8" /\ parts[5] = "4"
      [] Len(parts) = 7 ->
        /\ IsAuroraMarker(parts[3])
        /\ LET suffix == SubSeq(parts, 4, 7) IN
               \/ parts[1] = "5" /\ parts[2] = "7" /\ suffix = AuroraMysql57HotfixParts
               \/ parts[1] = "8" /\ parts[2] = "0" /\ suffix = AuroraMysqlHotfixParts
      [] OTHER -> FALSE
AuroraMysqlVersionError(parts) ==
    LET admitted ==
        CASE Len(parts) = 1 -> IsCanonical(parts[1])
          [] Len(parts) = 2 -> IsCanonical(parts[1]) /\ AuroraMysqlMinor(parts[2])
          [] Len(parts) = 3 ->
            /\ IsCanonical(parts[1]) /\ AuroraMysqlMinor(parts[2]) /\ IsCanonical(parts[3])
          [] Len(parts) = 4 ->
            parts \in {AuroraMysql57HotfixParts, AuroraMysqlHotfixParts}
                \/ AuroraMysql84HotfixForm(parts)
          [] OTHER -> AuroraMysqlPrefixedForm(parts)
    IN IF admitted THEN "none" ELSE "InvalidEngineVersion"
AuroraPostgresVersionError(parts) ==
    IF Len(parts) = 2 /\ IsCanonical(parts[1]) /\ IsLimitless(parts[2]) THEN "none"
    ELSE DottedVersionError(parts, 1, 3)

HasTagDigits(part, shape, tagBytes) ==
    LET atom == Part(part) IN atom.shape = shape /\ atom.len > tagBytes
IsOracleReleaseStamp(part, shape) ==
    LET atom == Part(part) IN
        IF atom.shape = shape THEN
            /\ atom.yearDigits = 4
            /\ atom.monthDigits = 2
            /\ atom.year > 0
            /\ atom.month \in 1..12
        ELSE FALSE
IsOracleMrpAtOrAfterRu(ru, mrp) ==
    IF IsOracleReleaseStamp(ru, "oracle-ru") /\ IsOracleReleaseStamp(mrp, "oracle-mrp") THEN
        LET ruAtom == Part(ru)
            mrpAtom == Part(mrp)
        IN 12 * mrpAtom.year + mrpAtom.month >= 12 * ruAtom.year + ruAtom.month
    ELSE FALSE
OracleUpdateForm(ru, release, revision) ==
    /\ IsOracleReleaseStamp(ru, "oracle-ru")
    /\ PositiveTaggedDecimal(revision, "r")
    /\ (IsOracleReleaseStamp(release, "oracle-rur")
        \/ IsOracleMrpAtOrAfterRu(ru, release)
        \/ PositiveTaggedDecimal(release, "spb-"))
OracleMajorForm(parts) ==
    IF Len(parts) = 1 THEN IsDecimalMajor(parts[1]) ELSE FALSE
CevAlphabet == {"0", "1", "2", "3", "4", "5", "6", "7", "8", "9",
                "a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m",
                "n", "o", "p", "q", "r", "s", "t", "u", "v", "w", "x", "y", "z", "_", "-"}
CevSegmentValid(segment) ==
    Len(segment) > 0 /\ \A i \in 1..Len(segment) : SubSeq(segment, i, i) \in CevAlphabet
CevSuffixForm(parts, prefixCount, maxVersionBytes) ==
    /\ Len(parts) > prefixCount
    /\ KeyLen(parts) <= maxVersionBytes
    /\ \A i \in (prefixCount + 1)..Len(parts) : CevSegmentValid(parts[i])
CevVersionForm(parts) ==
    /\ CevSuffixForm(parts, 1, MaxCevVersionBytes)
    /\ IsDecimalMajor(parts[1])
OracleForm(parts) ==
    LET n == Len(parts) IN
        IF n = 1 THEN OracleMajorForm(parts)
        ELSE IF n \in {4, 5, 7} THEN
            /\ CanonicalPrefix(parts, 4)
            /\ IF n = 4 THEN TRUE
               ELSE IF n = 5 THEN HasTagDigits(parts[5], "v-tag", 1)
               ELSE OracleUpdateForm(parts[5], parts[6], parts[7])
        ELSE FALSE
OracleReleaseTag(part) ==
    \/ Len(part) >= 3 /\ SubSeq(part, 1, 3) = "ru-"
    \/ Len(part) >= 4 /\ SubSeq(part, 1, 4) \in {"rur-", "mrp-", "spb-"}
OracleRuTailReserved(parts) ==
    IF Len(parts) >= 5 THEN
        /\ \A i \in 2..4 : IsDecimalDigits(parts[i])
        /\ \E i \in 5..Len(parts) : OracleReleaseTag(parts[i])
    ELSE FALSE
CustomOracleForm(parts) ==
    OracleForm(parts) \/ (~OracleRuTailReserved(parts) /\ CevVersionForm(parts))
SqlServerVTag(part) ==
    /\ Len(part) > 1 /\ SubSeq(part, 1, 1) = "v"
    /\ IsDecimalDigits(SubSeq(part, 2, Len(part)))
SqlServerCevForm(parts, maxVersionBytes) ==
    /\ CevSuffixForm(parts, 4, maxVersionBytes)
    /\ KeyLen(SubSeq(parts, 5, Len(parts))) <= MaxSqlServerCevSuffixBytes
SqlServerForm(parts, policy) ==
    LET n == Len(parts) IN
        IF n = 2 THEN
            /\ IsCanonical(parts[1]) /\ IsNumeric(parts[2]) /\ Part(parts[2]).len = 2
        ELSE IF n < 4 THEN FALSE
        ELSE
            /\ NumericPrefix(parts, 4)
            /\ IF n = 4 THEN TRUE
               ELSE IF policy \in {"standard", "developer"} /\ n = 5 /\ SqlServerVTag(parts[5]) THEN TRUE
               ELSE IF policy = "developer" THEN SqlServerCevForm(parts, MaxDeveloperSqlServerCevVersionBytes)
               ELSE IF policy = "custom" THEN SqlServerCevForm(parts, MaxCustomSqlServerCevVersionBytes)
               ELSE FALSE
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
CustomOracleEngines == {"custom-oracle", "custom-oracle-ee", "custom-oracle-ee-cdb",
                        "custom-oracle-se2", "custom-oracle-se2-cdb"}
CustomSqlServerEngines == {"custom-sqlserver-ee", "custom-sqlserver-se", "custom-sqlserver-web",
                           "custom-sqlserver-dev"}
StandardSqlServerEngines == {"sqlserver", "sqlserver-ee", "sqlserver-se", "sqlserver-ex", "sqlserver-web"}
DeveloperSqlServerEngines == {"sqlserver-dev-ee", "sqlserver-dev-se"}
SqlServerEngines == StandardSqlServerEngines \cup CustomSqlServerEngines \cup DeveloperSqlServerEngines
SqlServerSuffixPolicy(engine) ==
    CASE engine \in StandardSqlServerEngines -> "standard"
      [] engine \in CustomSqlServerEngines -> "custom"
      [] engine \in DeveloperSqlServerEngines -> "developer"
      [] OTHER -> "none"
Db2Engines == {"db2", "db2-se", "db2-ae", "db2-ce"}

FallbackVersionError(parts) ==
    IF Len(parts) = 3 /\ AllCanonical(parts) THEN "none"
    ELSE IF Len(parts) = 2 /\ AllCanonical(parts) THEN "AmbiguousEngineVersion"
    ELSE "InvalidEngineVersion"
LegacyAuroraParts == <<"5", "6", "10a">>
VersionErrorWithoutAmbiguity(engine, parts) ==
    IF engine = "postgres" THEN PostgresVersionError(parts)
    ELSE IF engine = "aurora-postgresql" THEN AuroraPostgresVersionError(parts)
    ELSE IF engine = "mysql" THEN MysqlVersionError(parts)
    ELSE IF engine = "mariadb" THEN DottedVersionError(parts, 2, 3)
    ELSE IF engine = "aurora-mysql" THEN AuroraMysqlVersionError(parts)
    ELSE IF engine \in CustomOracleEngines THEN
        IF CustomOracleForm(parts) THEN "none" ELSE "InvalidEngineVersion"
    ELSE IF engine \in OracleEngines THEN IF OracleForm(parts) THEN "none" ELSE "InvalidEngineVersion"
    ELSE IF engine \in SqlServerEngines THEN
        IF SqlServerForm(parts, SqlServerSuffixPolicy(engine)) THEN "none" ELSE "InvalidEngineVersion"
    ELSE IF engine \in Db2Engines THEN IF Db2Form(parts) THEN "none" ELSE "InvalidEngineVersion"
    ELSE IF engine = "aurora" /\ parts = LegacyAuroraParts THEN "none"
    ELSE FallbackVersionError(parts)
VersionErrorFor(engine, parts) ==
    IF KeyLen(parts) > MaxCalendarKeyBytes THEN "InvalidEngineVersion"
    ELSE IF AnyAmbiguous(parts) THEN "AmbiguousEngineVersion"
    ELSE VersionErrorWithoutAmbiguity(engine, parts)

ShortAdmittedEngineFixtures == OracleEngines \cup SqlServerEngines \cup Db2Engines
    \cup {"mysql", "postgres", "mariadb", "aurora", "aurora-postgresql", "aurora-mysql",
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
    \cup {"MySQL", "mysql-", "postgress", "", "none"}
SupportedKinds == {"StandardSupportEnd", "ExtendedSupportEnd"}
KindTexts == {"StandardSupportEnd", "ExtendedSupportEnd", "Deprecation", "Block", "none"}

Row(engine, parts, kind, date, source) ==
    [engine |-> engine, parts |-> parts, kind |-> kind, date |-> date, source |-> source]
CalendarTarget(row) ==
    [engine |-> row.engine, version |-> row.parts, kind |-> row.kind, date |-> row.date,
     sourceId |-> row.source.id]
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
Errors == {"none", "InvalidEngineId", "AmbiguousEngineVersion", "InvalidEngineVersion",
           "UnsupportedMilestoneKind", "InvalidDate", "MissingSourceId", "SourceIdTooLong"}

Fixture(input, expectedError) == [input |-> input, expectedError |-> expectedError]
AuroraMysql84Row ==
    Row("aurora-mysql", <<"8", "4", "mysql_aurora", "8", "4", "7">>,
        "StandardSupportEnd", D20310405, SrcAuroraMysql84First)
AuroraMysql84PaddedPatchFixture ==
    Fixture([AuroraMysql84Row EXCEPT !.parts[6] = "07"], "InvalidEngineVersion")

====
