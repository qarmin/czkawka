//! Keeps the CPU running while a scan works, so that Android does not throttle the worker when the screen goes off.

/// Held for the length of a scan; a no-op outside of Android.
pub struct ScanWakeLock(#[cfg(target_os = "android")] Option<android::Held>);

impl ScanWakeLock {
    pub fn acquire() -> Self {
        #[cfg(target_os = "android")]
        return Self(android::acquire());
        #[cfg(not(target_os = "android"))]
        Self()
    }
}

#[cfg(target_os = "android")]
impl Drop for ScanWakeLock {
    fn drop(&mut self) {
        if let Some(held) = self.0.take() {
            android::release(&held);
        }
    }
}

#[cfg(target_os = "android")]
mod android {
    use jni::{
        Env, jni_sig, jni_str,
        objects::{Global, JObject, JValue},
        signature::RuntimeMethodSignature,
    };
    use zelazo::android::{AndroidContext, BridgeResult};

    const POWER_SERVICE: &str = "power";
    const PARTIAL_WAKE_LOCK: i32 = 1;
    const NEW_WAKE_LOCK_SIGNATURE: &str = "(ILjava/lang/String;)Landroid/os/PowerManager$WakeLock;";
    const ACQUIRE_WITH_TIMEOUT_SIGNATURE: &str = "(J)V";
    const TAG: &str = "cedinia:scan";
    const TIMEOUT_MILLIS: i64 = 60 * 60 * 1000;

    pub type Held = Global<JObject<'static>>;

    pub fn acquire() -> Option<Held> {
        match try_acquire() {
            Ok(held) => Some(held),
            Err(error) => {
                log::warn!("wake lock: cannot acquire: {error}");
                None
            }
        }
    }

    fn try_acquire() -> BridgeResult<Held> {
        AndroidContext::current()?.attach(|env, activity| {
            let held = new_lock(env, activity).and_then(|lock| {
                let signature =
                    RuntimeMethodSignature::from_str(ACQUIRE_WITH_TIMEOUT_SIGNATURE).expect("valid JNI signature");
                env.call_method(
                    &lock,
                    jni_str!("acquire"),
                    signature.method_signature(),
                    &[JValue::Long(TIMEOUT_MILLIS)],
                )?;
                Ok(env.new_global_ref(&lock)?)
            });
            if held.is_err() {
                env.exception_clear();
            }
            held
        })
    }

    fn new_lock<'env>(env: &mut Env<'env>, activity: &JObject<'_>) -> BridgeResult<JObject<'env>> {
        let service = env.new_string(POWER_SERVICE)?;
        let power: JObject = env
            .call_method(
                activity,
                jni_str!("getSystemService"),
                jni_sig!((name: java.lang.String) -> java.lang.Object),
                &[JValue::Object(&service)],
            )?
            .l()?;
        let tag = env.new_string(TAG)?;
        let signature = RuntimeMethodSignature::from_str(NEW_WAKE_LOCK_SIGNATURE).expect("valid JNI signature");
        Ok(env
            .call_method(
                &power,
                jni_str!("newWakeLock"),
                signature.method_signature(),
                &[JValue::Int(PARTIAL_WAKE_LOCK), JValue::Object(&tag)],
            )?
            .l()?)
    }

    pub fn release(held: &Held) {
        let released = AndroidContext::current().and_then(|context| {
            context.attach(|env, _activity| {
                let result = env.call_method(held, jni_str!("release"), jni_sig!(() -> void), &[]);
                if result.is_err() {
                    env.exception_clear();
                }
                Ok(result.map(drop)?)
            })
        });
        if let Err(error) = released {
            log::warn!("wake lock: cannot release: {error}");
        }
    }
}
