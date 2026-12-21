"""python3 -m unittest discover -s infra/self-hosted -p 'test_*.py'."""
import json
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).parent))
from storage_events import s3_message, uploaded_object  # noqa: E402


def event(key, **entry):
    return {"event_type": "create", "key": key, "message": {"new_entry": {"attributes": {"file_size": 2}, **entry}}}


class EventsTest(unittest.TestCase):
    def test_a_finished_upload_is_reported(self):
        self.assertEqual(uploaded_object(event("/buckets/docs/user|a@b/id 1/6")), ("docs", "user|a@b/id 1/6", 2))

    def test_other_changes_are_ignored(self):
        for other in (event("/buckets/docs"), event("/buckets/docs/dir", is_directory=True),
                      event("/buckets/docs/.uploads/x/0001.part"), event("/etc/buckets/docs/x"),
                      {"key": "/buckets/docs/x", "message": {}}, {}):
            self.assertIsNone(uploaded_object(other), other)

    def test_the_key_is_encoded_as_s3_does(self):
        record = json.loads(s3_message("docs", "user|a@b/id 1/6", 2, 0))["Records"][0]
        self.assertEqual(record["s3"]["object"]["key"], "user%7Ca%40b/id+1/6")
        self.assertEqual((record["eventName"], record["eventTime"]), ("ObjectCreated:Put", "1970-01-01T00:00:00.000Z"))


if __name__ == "__main__":
    unittest.main()
