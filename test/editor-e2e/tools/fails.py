"""fails.py FOLDER: what failed in the report.zip of a run, where, and the pictures of it."""
import base64, json, re, sys, zipfile

folder = sys.argv[1]
report = json.loads(zipfile.ZipFile(f"{folder}/report.zip").read("test-results/report.json"))
count = 0


def plain(text):
    return re.sub("\x1b\\[[0-9;]*m", "", text or "")


def look(suite):
    global count
    for spec in suite.get("specs", []):
        for test in spec["tests"]:
            if test["status"] != "unexpected":
                continue
            count += 1
            last = test["results"][-1]
            print(f"#{count} {test['projectName']} {spec['file']} {spec['title']}")
            for error in last.get("errors", [])[:3]:
                print(plain(error.get("message"))[:900])
                print("  at", (error.get("location") or {}).get("line"))
            for one in last["attachments"]:
                if one.get("body") and "png" in one["contentType"]:
                    path = f"{folder}/{count}-{re.sub('[^A-Za-z0-9]+', '-', one['name'])}.png"
                    with open(path, "wb") as file:
                        file.write(base64.b64decode(one["body"]))
                    print("  ", path)
                elif one.get("body") and "markdown" not in one["contentType"]:
                    print("  ", one["name"], base64.b64decode(one["body"])[:600])
    for inner in suite.get("suites", []):
        look(inner)


for suite in report["suites"]:
    look(suite)
