use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        reviewed_missing_binding(
            "ApplyGuardrail",
            &[
                "guardrailIdentifier",
                "guardrailVersion",
                "source",
                "content",
            ],
            "The action to apply a guardrail. For troubleshooting some of the common errors you might encounter when using the ApplyGuardrail API, see Troubleshooting Amazon Bedrock API Error Codes in the Amazon Bedrock User Guide",
        ),
        reviewed_missing_binding(
            "Converse",
            &["modelId"],
            "Sends messages to the specified Amazon Bedrock model. Converse provides a consistent interface that works with all models that support messages. This allows you to write code once and use it with different models. If a model has…",
        ),
        reviewed_missing_binding(
            "ConverseStream",
            &["modelId"],
            "Sends messages to the specified Amazon Bedrock model and returns the response in a stream. ConverseStream provides a consistent API that works with all Amazon Bedrock models that support messages. This allows you to write code…",
        ),
        reviewed_missing_binding(
            "CountTokens",
            &["modelId", "input"],
            "Returns the token count for a given inference request. This operation helps you estimate token usage before sending requests to foundation models by returning the token count that would be used if the same input were sent to the…",
        ),
        reviewed_missing_binding(
            "GetAsyncInvoke",
            &["invocationArn"],
            "Retrieve information about an asynchronous invocation.",
        ),
        reviewed_missing_binding(
            "InvokeGuardrailChecks",
            &["messages", "checks"],
            "Evaluates messages against inline guardrail checks. You specify the check configurations directly in the request, and Amazon Bedrock returns per-check results with severity or confidence scores.",
        ),
        reviewed_missing_binding(
            "InvokeModel",
            &["modelId"],
            "Invokes the specified Amazon Bedrock model to run inference using the prompt and inference parameters provided in the request body. You use model inference to generate text, images, and embeddings. For example code, see Invoke…",
        ),
        reviewed_missing_binding(
            "InvokeModelWithBidirectionalStream",
            &["modelId", "body"],
            "Invoke the specified Amazon Bedrock model to run inference using the bidirectional stream. The response is returned in a stream that remains open for 8 minutes. A single session can contain multiple prompts and responses from the…",
        ),
        reviewed_missing_binding(
            "InvokeModelWithResponseStream",
            &["modelId"],
            "Invoke the specified Amazon Bedrock model to run inference using the prompt and inference parameters provided in the request body. The response is returned in a stream. To see if a model supports streaming, call…",
        ),
        (
            "ListAsyncInvokes",
            OperationOverlay {
                queryable: vec![path("invocationArn")?],
                ..super::regional_arn(
                    "asyncInvokeSummaries",
                    "invocationArn",
                    Some(("nextToken", "nextToken")),
                )?
            },
        ),
        reviewed_missing_binding(
            "StartAsyncInvoke",
            &["modelId", "modelInput", "outputDataConfig"],
            "Starts an asynchronous invocation. This operation requires permission for the bedrock:InvokeModel action. To deny all inference access to resources that you specify in the modelId field, you need to deny access to the…",
        ),
    ])
}
