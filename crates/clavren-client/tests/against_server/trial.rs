/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 10:51:11.979943
+ Revised: 	2026/12/28 14:23:41.072498
*/

//! A trial against the real server: it starts, is counted, ends when its data is deleted, and
//! a key goes on from there. A product without one goes on as before.

use super::*;

fn trying(running: &Running) -> Arc<Client> {
    let public_key = encoding::encode(tokens::public_key(&running.keys, 1).as_bytes());
    let config = clavren_client::Config::new(PRODUCT, trusted_keys(&[("v1", &public_key)]).unwrap(), "1.0.0");
    let transport = HttpTransport::new(&running.url);
    let store = Box::new(MemoryStore::default());
    Arc::new(Client::new(config.with_trial_on("this computer"), store, Box::new(transport), Box::new(SystemClock)))
}

async fn set_trial(running: &Running, minutes: Option<i32>) {
    sqlx::query("UPDATE products SET trial_minutes = $1").bind(minutes).execute(&running.pool).await.unwrap();
}

#[sqlx::test(migrations = false)]
async fn a_trial_runs_out_and_a_key_goes_on(_pool: PgPoolOptions, options: PgConnectOptions) {
    let running = start(options).await;
    let (_, key) = issue(&running).await;
    let client = trying(&running);
    assert_eq!(on_computer(&client, |client| client.check().unwrap()).await, Outcome::NeedsActivation, "no trial");

    set_trial(&running, Some(40)).await;
    let minutes = |count: u64| Duration::from_secs(count * 60);
    let trial = |left: u64| Outcome::Trial { remaining: minutes(left), limit: minutes(40) };
    assert_eq!(on_computer(&client, |client| client.check().unwrap()).await, trial(40));
    let played = on_computer(&client, |client| {
        for _ in 0..20 {
            client.count_trial(Duration::from_secs(60)).unwrap();
        }
        client.check().unwrap()
    });
    assert_eq!(played.await, trial(20));

    // the data deleted: a new client with nothing saved, which holds no trial
    let again = trying(&running);
    assert_eq!(on_computer(&again, |client| client.check().unwrap()).await, Outcome::TrialEnded);
    assert!(on_computer(&again, move |client| client.activate(&key).unwrap()).await.is_licensed());
    running.stop.send(()).unwrap();
}
