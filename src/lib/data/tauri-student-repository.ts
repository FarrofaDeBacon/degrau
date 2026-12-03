import { invoke } from "@tauri-apps/api/core";
import type { StudentRepository } from "./student-repository";
import type { CreateStudentInput, Student } from "./types";

export class TauriStudentRepository implements StudentRepository {
  async listStudents(): Promise<Student[]> {
    return invoke<Student[]>("list_students");
  }

  async createStudent(input: CreateStudentInput): Promise<Student> {
    return invoke<Student>("create_student", {
      payload: {
        name: input.name,
        birth_year: input.birth_year ?? null,
      },
    });
  }
}
