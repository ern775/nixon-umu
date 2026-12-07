mod runner;
use runner::Runner;

fn main() {
    let runner = Runner::default();
    runner.run();
}
