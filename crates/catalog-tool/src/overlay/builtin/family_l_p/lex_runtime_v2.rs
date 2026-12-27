use crate::classes::DenyReason;

define_overlay! { "lex-runtime-v2";
    deny(DenyReason::Mutating) => [DeleteSession, PutSession],
    deny(DenyReason::Content) => [GetSession, RecognizeText, RecognizeUtterance, StartConversation],
}
