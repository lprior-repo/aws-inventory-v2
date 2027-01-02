use super::*;

const SKEWED: Reply = Reply {
    status: "403 Forbidden",
    headers: "date: Tue, 01 Jan 2030 12:30:00 GMT\r\n",
    body: b"{\"__type\":\"InvalidSignatureException\",\"message\":\"Signature expired\"}",
};

fn signed_dates(seen: &Mutex<Exchanges>) -> TestResult<Vec<String>> {
    let seen_guard = seen.lock().map_err(|_| "exchange log poisoned")?;
    seen_guard
        .iter()
        .map(|(head, _)| {
            head.lines()
                .filter_map(|line| line.split_once(':'))
                .find(|(name, _)| name.eq_ignore_ascii_case("x-amz-date"))
                .map(|(_, value)| value.trim().to_owned())
                .ok_or_else(|| "request has no signing date".into())
        })
        .collect()
}

#[tokio::test]
async fn a_rejected_skewed_call_is_signed_again_once_on_the_server_clock() -> TestResult {
    let (address, seen) = replay(SKEWED).await?;
    let context = context(&format!("http://{address}"), MemberExclusions::default()).await?;
    for _ in 0..2 {
        let result = invoke(
            services()?,
            &context,
            OperationTarget {
                service: "dynamodb",
                operation: "ListTables",
                signing_name: None,
            },
            limited_list_tables_input()?,
        )
        .await;
        ensure(result.is_err(), "a rejected call still fails")?;
    }
    let dates = signed_dates(&seen)?;
    same(&dates.len(), &3, "only the first call is repeated")?;
    let server_clock = |date: &String| date.starts_with("20300101T12");
    ensure(
        dates.iter().map(server_clock).eq([false, true, true]),
        "calls after the rejection are signed on the server clock",
    )
}

#[tokio::test]
async fn a_rejected_call_on_a_correct_clock_is_not_repeated() -> TestResult {
    let undated = Reply {
        headers: "",
        ..SKEWED
    };
    let (address, seen) = replay(undated).await?;
    let context = context(&format!("http://{address}"), MemberExclusions::default()).await?;
    let result = invoke(
        services()?,
        &context,
        OperationTarget {
            service: "dynamodb",
            operation: "ListTables",
            signing_name: None,
        },
        limited_list_tables_input()?,
    )
    .await;
    ensure(result.is_err(), "a rejected call still fails")?;
    same(&signed_dates(&seen)?.len(), &1, "request count")
}
