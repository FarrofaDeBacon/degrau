import { mockCreateStudent, mockListStudents } from "./mock-backend";
import type { StudentRepository } from "./student-repository";
import type { CreateStudentInput, Student } from "./types";

export class MockStudentRepository implements StudentRepository {
  async listStudents(): Promise<Student[]> {
    return mockListStudents();
  }

  async createStudent(input: CreateStudentInput): Promise<Student> {
    return mockCreateStudent(input);
  }
}
