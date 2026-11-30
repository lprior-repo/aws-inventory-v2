# Smithy protocol test fixtures

Seven complete Smithy JSON ASTs used as offline test oracles by `aws-wire` tests.
They are test payload only, never operator configuration or runtime input.
Keys are sorted, UTF-8, LF line endings; no cases are filtered or edited.

- Source: <https://github.com/smithy-lang/smithy> at commit `981f95a2cae567752b70749c1f04502c076a7a63` (release 1.75.0).
- Checked against [Smithy 1.75.1](https://github.com/smithy-lang/smithy/releases/tag/1.75.1)
  (`9198294b04754622dcd48cfc0ecc60a6acff375d`): the protocol-test source trees
  are identical to 1.75.0. The vendored ASTs and checksums remain unchanged.
- License: Apache-2.0, see `LICENSE` and `NOTICE` in this directory (verbatim upstream files).

| File | SHA-256 |
| --- | --- |
| `awsJson1_0.json` | `313abe1d8f8e4ccdda493f98ea2dd9f0e6551b913de35246b84def7139d1deee` |
| `awsJson1_1.json` | `e97baaff510f3ad879accf24dc69db2725b80fb70ce1319db47766cbd92d4c33` |
| `awsQuery.json` | `98ec0420f78aa66f64b12128ea37eda148fac69e9eef9e7f8ad98f48cc7f0245` |
| `ec2Query.json` | `65056764e96839b980366c1690fb62b7f90d8f404ae1827596f76c09264bff63` |
| `restJson1.json` | `1d9dde5a1be7db3c56e81e8109aee928f2a606a5147ef1f0d1d3dde1ff157dfb` |
| `restXml.json` | `ebcf156e461a0d53efb7d3257187f9f83b3f058836eaea32ac6b11708793e6d5` |
| `rpcv2Cbor.json` | `432d6ef6ab2b0d4d9c65965615ca068937832c3969ec03da5a2c2f171826b93a` |

Verify with `sha256sum -c` against the table above.
