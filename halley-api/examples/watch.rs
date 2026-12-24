use halley_api::{Client, EventTopic};

fn main() -> halley_api::Result<()> {
    let client = Client::connect()?;
    let mut subscription =
        client.subscribe([EventTopic::Outputs, EventTopic::Windows, EventTopic::Config])?;

    println!(
        "snapshot {}: {} outputs, {} windows",
        subscription.initial.sequence,
        subscription.initial.outputs.len(),
        subscription.initial.windows.len(),
    );
    for event in &mut subscription.events {
        println!("{:?}", event?);
    }
    Ok(())
}
