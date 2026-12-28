use vstd::prelude::*;

verus! {
    fn settle(waiting: bool, fate: u8) -> (receipt: (bool, bool, u8))
        requires fate <= 3,
        ensures
            receipt.0 == (fate != 0),
            receipt.1 == (fate == 2),
            !waiting ==> receipt.2 == 0,
            waiting ==> ((receipt.2 == 1) <==> (fate == 0)),
            waiting ==> ((receipt.2 == 2) <==> (fate == 1)),
            waiting ==> ((receipt.2 == 3) <==> (fate >= 2)),
            receipt.2 == 2 ==> receipt.0 && !receipt.1,
            receipt.2 == 3 ==> receipt.0,
    {
        let observed = if !waiting { 0 } else if fate == 0 { 1 }
                       else if fate == 1 { 2 } else { 3 };
        (fate != 0, fate == 2, observed)
    }

    fn main() {
        report(false, 0, settle(false, 0));
        report(false, 1, settle(false, 1));
        report(false, 2, settle(false, 2));
        report(false, 3, settle(false, 3));
        report(true, 0, settle(true, 0));
        report(true, 1, settle(true, 1));
        report(true, 2, settle(true, 2));
        report(true, 3, settle(true, 3));
    }

    #[verifier::external_body]
    fn report(waiting: bool, fate: u8, receipt: (bool,bool,u8)) {
        println!("{} {} {} {} {}", u8::from(waiting), fate, u8::from(receipt.0),
            u8::from(receipt.1), receipt.2);
    }
}
