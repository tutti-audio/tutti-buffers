mod i24 {

    use super::super::I24;
    use crate::contract::{RangeContract, check_range_contract};

    #[test]
    fn i24_keeps_the_range_checked_contract() {
        check_range_contract(&RangeContract {
            new: I24::new,
            get: I24::get,
            valid: &[
                -8_388_608, -8_388_607, -256, -1, 0, 1, 255, 65_536, 8_388_607,
            ],
            invalid: &[-8_388_609, 8_388_608, i32::MIN, i32::MAX],
        });
    }
}
