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

mod clips {

    use super::super::Clips;

    #[test]
    fn clips_add_and_saturate() {
        assert_eq!(Clips::new(2) + Clips::new(3), Clips::new(5));
        assert_eq!(Clips::new(u64::MAX) + Clips::new(1), Clips::new(u64::MAX));
        assert_eq!(
            [Clips::new(1), Clips::new(4)].into_iter().sum::<Clips>(),
            Clips::new(5)
        );
        assert_eq!(Clips::default(), Clips::ZERO);
    }
}
