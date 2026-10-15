trait MustValue<T> {
    fn must(self, context: &str) -> T;
}

impl<T, E: core::fmt::Display> MustValue<T> for Result<T, E> {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "test fixture construction depends on non-const external or harness APIs"
        )
    )]
    fn must(self, context: &str) -> T {
        match self {
            Ok(value) => value,
            Err(error) => {
                assert!(false, "{context}: {error}");
                std::process::abort();
            }
        }
    }
}

impl<T> MustValue<T> for Option<T> {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "test fixture construction depends on non-const external or harness APIs"
        )
    )]
    fn must(self, context: &str) -> T {
        match self {
            Some(value) => value,
            None => {
                assert!(false, "{context}");
                std::process::abort();
            }
        }
    }
}

trait MustError<E> {
    fn must_err(self, context: &str) -> E;
}

impl<T, E> MustError<E> for Result<T, E> {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "test fixture construction depends on non-const external or harness APIs"
        )
    )]
    fn must_err(self, context: &str) -> E {
        match self {
            Err(error) => error,
            Ok(_) => {
                assert!(false, "{context}");
                std::process::abort();
            }
        }
    }
}
