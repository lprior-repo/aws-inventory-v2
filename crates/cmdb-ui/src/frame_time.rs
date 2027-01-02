use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::time::Instant;

pub struct FrameTimeRecorder {
    output: Option<File>,
    last_frame: Instant,
    frames: u64,
}

impl FrameTimeRecorder {
    pub fn from_env() -> Result<Self, String> {
        match std::env::var_os("CMDB_UI_FRAME_LOG") {
            Some(path) => Self::to_path(Path::new(&path)),
            None => Ok(Self::disabled()),
        }
    }

    pub fn disabled() -> Self {
        Self::with_output(None)
    }

    pub fn to_path(path: &Path) -> Result<Self, String> {
        let file =
            File::create(path).map_err(|error| format!("frame log {}: {error}", path.display()))?;
        Ok(Self::with_output(Some(file)))
    }

    fn with_output(output: Option<File>) -> Self {
        Self {
            output,
            last_frame: Instant::now(),
            frames: 0,
        }
    }

    pub fn frame(&mut self, node_count: usize) -> u64 {
        let elapsed = u64::try_from(self.last_frame.elapsed().as_millis()).unwrap_or(u64::MAX);
        self.last_frame = Instant::now();
        self.frames = self.frames.saturating_add(1);
        if let Some(file) = self.output.as_mut() {
            let line = format!("{},{elapsed},{node_count}\n", self.frames);
            if let Err(error) = file.write_all(line.as_bytes()) {
                cmdb_ui::output::stderr(format_args!(
                    "frame log write failed, recording stopped: {error}\n"
                ));
                self.output = None;
            }
        }
        elapsed
    }

    pub fn shutdown(&mut self) {
        if let Some(mut file) = self.output.take()
            && let Err(error) = file.flush()
        {
            cmdb_ui::output::stderr(format_args!("frame log flush failed: {error}\n"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    #[test]
    fn given_log_path_when_frames_recorded_then_each_line_has_index_elapsed_and_nodes() -> TestResult
    {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("frames.csv");
        let mut recorder = FrameTimeRecorder::to_path(&path)?;
        recorder.frame(10);
        recorder.frame(25);
        recorder.shutdown();
        let content = std::fs::read_to_string(&path)?;
        let rows: Vec<Vec<&str>> = content
            .lines()
            .map(|line| line.split(',').collect())
            .collect();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows.iter().map(|row| row.len()).collect::<Vec<_>>(), [3, 3]);
        assert_eq!(
            rows.iter()
                .map(|row| row.first().copied())
                .collect::<Vec<_>>(),
            [Some("1"), Some("2")]
        );
        assert_eq!(
            rows.iter()
                .map(|row| row.get(2).copied())
                .collect::<Vec<_>>(),
            [Some("10"), Some("25")]
        );
        assert!(
            rows.iter()
                .all(|row| row.get(1).is_some_and(|field| field.parse::<u64>().is_ok()))
        );
        Ok(())
    }

    #[test]
    fn given_existing_log_when_recorder_starts_then_old_trace_is_discarded() -> TestResult {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("frames.csv");
        std::fs::write(&path, "stale\n")?;
        let mut recorder = FrameTimeRecorder::to_path(&path)?;
        recorder.frame(1);
        recorder.shutdown();
        assert!(!std::fs::read_to_string(&path)?.contains("stale"));
        Ok(())
    }

    #[test]
    fn given_unwritable_log_path_when_opened_then_error_names_the_path() {
        let error = FrameTimeRecorder::to_path(Path::new("/nonexistent-dir/frames.csv"))
            .err()
            .unwrap_or_default();
        assert!(error.contains("/nonexistent-dir/frames.csv"), "{error}");
    }

    #[test]
    fn given_disabled_recorder_when_frame_recorded_then_nothing_is_written_and_time_is_returned() {
        let mut recorder = FrameTimeRecorder::disabled();
        let _elapsed = recorder.frame(5);
        assert!(recorder.output.is_none());
    }

    #[test]
    fn given_first_frame_when_recorded_then_elapsed_is_near_zero_and_frame_is_one() -> TestResult {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("frames.csv");
        let mut recorder = FrameTimeRecorder::to_path(&path)?;
        let elapsed = recorder.frame(0);
        assert!(elapsed < 1_000, "{elapsed}");
        assert_eq!(recorder.frames, 1);
        recorder.shutdown();
        let content = std::fs::read_to_string(&path)?;
        let fields: Vec<&str> = content.trim_end().split(',').collect();
        assert_eq!(fields.first().copied(), Some("1"));
        assert!(
            fields
                .get(1)
                .is_some_and(|f| f.parse::<u64>().is_ok_and(|e| e < 1_000))
        );
        assert_eq!(fields.get(2).copied(), Some("0"));
        Ok(())
    }

    #[test]
    fn given_frame_after_a_wait_when_recorded_then_elapsed_covers_the_wait() -> TestResult {
        let mut recorder = FrameTimeRecorder::disabled();
        recorder.frame(0);
        std::thread::sleep(std::time::Duration::from_millis(50));
        let elapsed = recorder.frame(0);
        assert!(elapsed >= 40, "{elapsed}");
        assert_eq!(recorder.frames, 2);
        Ok(())
    }

    #[test]
    fn given_frame_counts_when_formatted_then_lines_are_index_elapsed_nodes() -> TestResult {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("frames.csv");
        let mut recorder = FrameTimeRecorder::to_path(&path)?;
        for node_count in [0, 1, usize::MAX] {
            recorder.frame(node_count);
        }
        recorder.shutdown();
        let content = std::fs::read_to_string(&path)?;
        let ends = content
            .lines()
            .map(|line| line.split_once(',').map(|(index, _)| index.to_owned()))
            .collect::<Vec<_>>();
        assert_eq!(
            ends,
            [
                Some("1".to_owned()),
                Some("2".to_owned()),
                Some("3".to_owned())
            ]
        );
        let node_counts = content
            .lines()
            .map(|line| line.rsplit(',').next().map(|value| value.to_owned()))
            .collect::<Vec<_>>();
        assert_eq!(
            node_counts,
            [
                Some("0".to_owned()),
                Some("1".to_owned()),
                Some(usize::MAX.to_string())
            ]
        );
        Ok(())
    }

    #[test]
    fn given_shutdown_when_called_twice_then_output_is_released() -> TestResult {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("frames.csv");
        let mut recorder = FrameTimeRecorder::to_path(&path)?;
        recorder.frame(1);
        recorder.shutdown();
        recorder.shutdown();
        assert!(recorder.output.is_none());
        assert_eq!(std::fs::read_to_string(&path)?.lines().count(), 1);
        Ok(())
    }
}
