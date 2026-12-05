import {
  mockArchiveStudent,
  mockCreateStudent,
  mockGetCurrentStudent,
  mockListStudents,
  mockSetCurrentStudent,
  mockUpdateStudent,
} from "./mock-backend";
import { requireMockParentSessionIfPinConfigured } from "./mock-panel-repository";
import type { StudentRepository } from "./student-repository";
import type { CreateStudentInput, Student, UpdateStudentInput } from "./types";

export class MockStudentRepository implements StudentRepository {
  async listStudents(): Promise<Student[]> {
    return mockListStudents();
  }

  async createStudent(input: CreateStudentInput): Promise<Student> {
    return mockCreateStudent(input);
  }

  async updateStudent(input: UpdateStudentInput): Promise<Student> {
    return mockUpdateStudent(input);
  }

  async archiveStudent(id: string, panelToken?: string | null): Promise<void> {
    requireMockParentSessionIfPinConfigured(panelToken);
    mockArchiveStudent(id);
  }

  async getCurrentStudent(): Promise<Student | null> {
    return mockGetCurrentStudent();
  }

  async setCurrentStudent(studentId: string): Promise<Student> {
    return mockSetCurrentStudent(studentId);
  }
}
