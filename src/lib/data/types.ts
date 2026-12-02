export interface AppStatus {
  app_version: string;
  database_ready: boolean;
  student_count: number;
  theme_preference: string | null;
}

export interface Setting {
  id: string;
  setting_key: string;
  setting_value: string;
  created_at: string;
  updated_at: string;
}

export interface Student {
  id: string;
  name: string;
  birth_year: number | null;
  active: boolean;
  created_at: string;
  updated_at: string;
  deleted_at: string | null;
}

export interface SetSettingInput {
  key: string;
  value: string;
}
