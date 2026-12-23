use fieldservice_metrics::{report_order, usage_timeseries, WorkOrder};

fn main() {
    let order = WorkOrder {
        id: std::env::args().nth(1).unwrap_or_else(|| "wo-demo-17".to_string()),
        photo_count: 3,
        dispatched: true,
        technician_followed_up: true,
    };
    match report_order(&order) {
        Ok(_) => println!("reported {} as complete", order.id),
        Err(error) => eprintln!("{error}"),
    }
    match usage_timeseries() {
        Ok(_) => println!("read platform usage with the same key"),
        Err(error) => eprintln!("{error}"),
    }
}
