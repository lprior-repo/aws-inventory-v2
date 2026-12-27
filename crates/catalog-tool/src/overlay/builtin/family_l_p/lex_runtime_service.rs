use crate::classes::DenyReason;

define_overlay! { "lex-runtime-service";
    deny(DenyReason::Mutating) => [DeleteSession, PutSession],
    deny(DenyReason::Content) => [GetSession, PostContent, PostText],
}
