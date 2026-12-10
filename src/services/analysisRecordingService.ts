import { invokeCommand } from './tauri';

export interface AnalysisRecordingStatus {
  available: boolean;
  armed: boolean;
  recording: boolean;
  hasReports: boolean;
  lastOutcome: 'completed' | 'failed' | 'cancelled' | 'interrupted' | null;
  lastTitle: string | null;
  error: string | null;
}

export const analysisRecordingService = {
  status: () => invokeCommand<AnalysisRecordingStatus>('get_analysis_recording'),
  arm: (armed: boolean) => invokeCommand<AnalysisRecordingStatus>('set_analysis_recording', { armed }),
  openFolder: () => invokeCommand<void>('open_analysis_reports'),
};
