use trans_bookmark::print_bookmark;

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();
    color_eyre::install().unwrap();

    print_bookmark("pdf_1_7.pdf").unwrap();
}
