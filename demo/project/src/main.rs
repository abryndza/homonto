mod config;

fn main() {
    let config = config::Config::default();
    // TODO: read the greeting from the command line
    println!("{}", greeter::greet(&config.name));
}
