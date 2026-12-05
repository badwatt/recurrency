use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NotificationPreference {
    pub channel: String,
    pub enabled: bool,
    pub reminder_days_before: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NotificationPreferencesResponse {
    pub preferences: Vec<NotificationPreference>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct UpdateNotificationPreferenceRequest {
    pub channel: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct UpdateNotificationPreferencesRequest {
    pub preferences: Vec<UpdateNotificationPreferenceRequest>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notification_preference_roundtrip() {
        let pref = NotificationPreference {
            channel: "email".into(),
            enabled: true,
            reminder_days_before: 3,
        };
        let json = serde_json::to_string(&pref).unwrap();
        let back: NotificationPreference = serde_json::from_str(&json).unwrap();
        assert_eq!(back.channel, "email");
        assert!(back.enabled);
        assert_eq!(back.reminder_days_before, 3);
    }

    #[test]
    fn notification_preferences_response() {
        let resp = NotificationPreferencesResponse {
            preferences: vec![
                NotificationPreference {
                    channel: "email".into(),
                    enabled: true,
                    reminder_days_before: 3,
                },
                NotificationPreference {
                    channel: "push".into(),
                    enabled: false,
                    reminder_days_before: 1,
                },
            ],
        };
        let json = serde_json::to_string(&resp).unwrap();
        let back: NotificationPreferencesResponse = serde_json::from_str(&json).unwrap();
        assert_eq!(back.preferences.len(), 2);
    }

    #[test]
    fn update_notification_preferences_request() {
        let req = UpdateNotificationPreferencesRequest {
            preferences: vec![UpdateNotificationPreferenceRequest {
                channel: "email".into(),
                enabled: true,
            }],
        };
        let json = serde_json::to_string(&req).unwrap();
        let back: UpdateNotificationPreferencesRequest = serde_json::from_str(&json).unwrap();
        assert_eq!(back.preferences.len(), 1);
        assert_eq!(back.preferences[0].channel, "email");
    }

    #[test]
    fn notification_preference_disabled() {
        let pref = NotificationPreference {
            channel: "push".into(),
            enabled: false,
            reminder_days_before: 0,
        };
        assert!(!pref.enabled);
        assert_eq!(pref.reminder_days_before, 0);
    }

    #[test]
    fn notification_preference_different_days() {
        for days in &[0_i32, 1, 3, 7, 14, 30] {
            let pref = NotificationPreference {
                channel: "email".into(),
                enabled: true,
                reminder_days_before: *days,
            };
            assert_eq!(pref.reminder_days_before, *days);
        }
    }

    #[test]
    fn notification_preference_debug() {
        let pref = NotificationPreference {
            channel: "email".into(),
            enabled: true,
            reminder_days_before: 3,
        };
        let debug = format!("{:?}", pref);
        assert!(debug.contains("NotificationPreference"));
    }

    #[test]
    fn notification_preference_clone() {
        let pref = NotificationPreference {
            channel: "email".into(),
            enabled: true,
            reminder_days_before: 3,
        };
        let cloned = pref.clone();
        assert_eq!(pref, cloned);
    }

    #[test]
    fn notification_preferences_response_empty() {
        let resp = NotificationPreferencesResponse {
            preferences: vec![],
        };
        assert!(resp.preferences.is_empty());
    }

    #[test]
    fn notification_preferences_response_debug() {
        let resp = NotificationPreferencesResponse {
            preferences: vec![],
        };
        let debug = format!("{:?}", resp);
        assert!(debug.contains("NotificationPreferencesResponse"));
    }

    #[test]
    fn update_notification_preference_request() {
        let req = UpdateNotificationPreferenceRequest {
            channel: "email".into(),
            enabled: false,
        };
        let json = serde_json::to_string(&req).unwrap();
        let back: UpdateNotificationPreferenceRequest = serde_json::from_str(&json).unwrap();
        assert_eq!(back.channel, "email");
        assert!(!back.enabled);
    }

    #[test]
    fn update_notification_preferences_multiple() {
        let req = UpdateNotificationPreferencesRequest {
            preferences: vec![
                UpdateNotificationPreferenceRequest {
                    channel: "email".into(),
                    enabled: true,
                },
                UpdateNotificationPreferenceRequest {
                    channel: "push".into(),
                    enabled: false,
                },
                UpdateNotificationPreferenceRequest {
                    channel: "in_app".into(),
                    enabled: true,
                },
            ],
        };
        assert_eq!(req.preferences.len(), 3);
    }

    #[test]
    fn notification_preference_off() {
        let pref = NotificationPreference {
            channel: "push".into(),
            enabled: false,
            reminder_days_before: 0,
        };
        assert!(!pref.enabled);
    }

    #[test]
    fn update_preferences_request_single() {
        let req = UpdateNotificationPreferenceRequest {
            channel: "email".into(),
            enabled: true,
        };
        assert_eq!(req.channel, "email");
        assert!(req.enabled);
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NotificationChannel {
    pub provider: String,
    pub enabled: bool,
    pub configured: bool,
    pub config: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct UpdateNotificationChannelRequest {
    pub enabled: bool,
    pub config: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SummaryNotificationSettings {
    pub enabled: bool,
    pub frequency: String,
    pub weekday: Option<i16>,
    pub day_of_month: Option<i16>,
    pub hour: i16,
    pub minute: i16,
    pub timezone: String,
    #[serde(default = "default_summary_period")]
    pub period: String,
    pub next_run_at: Option<DateTime<Utc>>,
    pub last_sent_at: Option<DateTime<Utc>>,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct UpdateSummaryNotificationSettingsRequest {
    pub enabled: bool,
    pub frequency: String,
    pub weekday: Option<i16>,
    pub day_of_month: Option<i16>,
    pub hour: i16,
    pub minute: i16,
    pub timezone: String,
    #[serde(default = "default_summary_period")]
    pub period: String,
}

fn default_summary_period() -> String {
    "current".to_string()
}
