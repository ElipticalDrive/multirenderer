//! The dynamic code of a node instance of one function, stated by naming that function's element
//! code: [`called`], for a function whose loop is one several nodes share (a map over a field,
//! a window's, a history's: `field::map::run` and its like); and that of a node instance of two,
//! its contract and its truth (`field::map::run_with_truth`).

/// The dynamic code of `$instance`, whose one function runs by `$run` (a loop taking the node, its
/// call, the roles of its ports `($role, ..)` where they are given, and the element function) over
/// `$f`, an element function as code built together takes it; with `$truth`, of a node of two
/// functions, `$run` also taking which one is called.
macro_rules! called {
    ($instance:ty, $run:path, ($($role:expr),+), $f:expr) => {
        impl ::mr_core::DynInstance for $instance {
            fn call(&mut self, _: usize, io: &mut ::mr_core::Io) {
                $run(self, io, ($($role),+), $f);
            }
        }
    };
    ($instance:ty, $run:path, ($($role:expr),+), $f:expr, $truth:expr) => {
        impl ::mr_core::DynInstance for $instance {
            fn call(&mut self, function: usize, io: &mut ::mr_core::Io) {
                $run(self, function, io, ($($role),+), $f, $truth);
            }
        }
    };
    ($instance:ty, $run:path, $f:expr) => {
        impl ::mr_core::DynInstance for $instance {
            fn call(&mut self, _: usize, io: &mut ::mr_core::Io) {
                $run(self, io, $f);
            }
        }
    };
}
pub(crate) use called;
