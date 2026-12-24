//! macOS system-audio capture: a global Core Audio process tap wrapped in a
//! private aggregate device, which cpal then reads like a microphone.
//! Requires macOS 14.4+. The dictionary layout follows cpal's own loopback
//! implementation (Apache-2.0), with a global tap instead of a per-device one.

use std::{
    ffi::{c_void, CStr},
    ptr::NonNull,
    sync::atomic::{AtomicU32, Ordering},
};

use anyhow::{anyhow, Result};
use cpal::traits::{DeviceTrait, HostTrait};
use objc2::{rc::Retained, AnyThread};
use objc2_core_audio::{
    kAudioAggregateDeviceIsPrivateKey, kAudioAggregateDeviceNameKey, kAudioAggregateDeviceTapAutoStartKey,
    kAudioAggregateDeviceTapListKey, kAudioAggregateDeviceUIDKey, kAudioSubTapDriftCompensationKey,
    kAudioSubTapUIDKey, AudioHardwareCreateAggregateDevice, AudioHardwareCreateProcessTap,
    AudioHardwareDestroyAggregateDevice, AudioHardwareDestroyProcessTap, AudioObjectID, CATapDescription,
    CATapMuteBehavior,
};
use objc2_core_foundation::{
    kCFAllocatorDefault, kCFTypeArrayCallBacks, kCFTypeDictionaryKeyCallBacks, kCFTypeDictionaryValueCallBacks,
    CFArray, CFDictionary, CFMutableDictionary, CFRetained, CFString,
};
use objc2_foundation::{NSArray, NSNumber, NSString};

static COUNTER: AtomicU32 = AtomicU32::new(0);

pub struct SystemTap {
    tap_id: AudioObjectID,
    aggregate_id: AudioObjectID,
}

impl Drop for SystemTap {
    fn drop(&mut self) {
        unsafe {
            if self.aggregate_id != 0 {
                let _ = AudioHardwareDestroyAggregateDevice(self.aggregate_id);
            }
            let _ = AudioHardwareDestroyProcessTap(self.tap_id);
        }
    }
}

fn cfstr(c: &'static CStr) -> CFRetained<CFString> {
    unsafe { CFString::with_c_string(kCFAllocatorDefault, c.as_ptr(), 0x0800_0100) }.unwrap()
}

unsafe fn set(dict: &CFMutableDictionary, key: &'static CStr, value: *const c_void) {
    CFMutableDictionary::set_value(Some(dict), &*cfstr(key) as *const _ as *const c_void, value);
}

fn properties(tap_uid: &Retained<NSString>, uid: &str, name: &str) -> CFRetained<CFDictionary> {
    unsafe {
        let yes = NSNumber::initWithBool(NSNumber::alloc(), true);
        let tap = CFMutableDictionary::new(
            kCFAllocatorDefault,
            2,
            &kCFTypeDictionaryKeyCallBacks,
            &kCFTypeDictionaryValueCallBacks,
        )
        .unwrap();
        set(&tap, kAudioSubTapUIDKey, &**tap_uid as *const _ as *const c_void);
        set(&tap, kAudioSubTapDriftCompensationKey, &*yes as *const _ as *const c_void);
        let list = [tap];
        let taps = CFArray::new(
            kCFAllocatorDefault,
            list.as_ptr() as *mut *const c_void,
            list.len() as _,
            &kCFTypeArrayCallBacks,
        )
        .unwrap();
        let dict = CFMutableDictionary::new(
            kCFAllocatorDefault,
            5,
            &kCFTypeDictionaryKeyCallBacks,
            &kCFTypeDictionaryValueCallBacks,
        )
        .unwrap();
        set(&dict, kAudioAggregateDeviceNameKey, &*CFString::from_str(name) as *const _ as *const c_void);
        set(&dict, kAudioAggregateDeviceUIDKey, &*CFString::from_str(uid) as *const _ as *const c_void);
        set(&dict, kAudioAggregateDeviceTapListKey, &*taps as *const _ as *const c_void);
        set(&dict, kAudioAggregateDeviceTapAutoStartKey, &*yes as *const _ as *const c_void);
        set(&dict, kAudioAggregateDeviceIsPrivateKey, &*yes as *const _ as *const c_void);
        CFRetained::cast_unchecked::<CFDictionary>(dict)
    }
}

/// Creates the tap and returns it as a cpal input device, plus a guard that
/// removes the tap when dropped (drop it after the stream).
pub fn open(host: &cpal::Host) -> Result<(cpal::Device, SystemTap)> {
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let uid = format!("local.meetingrecorder.tap.{pid}.{n}");
    let name = format!("Meeting Recorder Tap {pid}.{n}");

    let (tap_id, tap_uid) = unsafe {
        let none: Retained<NSArray<NSNumber>> = NSArray::new();
        let desc = CATapDescription::initStereoGlobalTapButExcludeProcesses(CATapDescription::alloc(), &none);
        desc.setMuteBehavior(CATapMuteBehavior::Unmuted);
        desc.setName(&NSString::from_str(&name));
        desc.setPrivate(true);
        let mut id: AudioObjectID = 0;
        let status = AudioHardwareCreateProcessTap(Some(desc.as_ref()), &mut id);
        if status != 0 {
            return Err(anyhow!("creating the system audio tap failed (OSStatus {status})"));
        }
        (id, desc.UUID().UUIDString())
    };
    let mut guard = SystemTap { tap_id, aggregate_id: 0 };

    let props = properties(&tap_uid, &uid, &name);
    let status = unsafe { AudioHardwareCreateAggregateDevice(props.as_ref(), NonNull::from(&mut guard.aggregate_id)) };
    if status != 0 {
        return Err(anyhow!("creating the capture device failed (OSStatus {status})"));
    }

    let device = host
        .input_devices()?
        .find(|d| d.id().map(|id| id.to_string().contains(&uid)).unwrap_or(false))
        .ok_or_else(|| anyhow!("capture device not visible to the audio host"))?;
    Ok((device, guard))
}
