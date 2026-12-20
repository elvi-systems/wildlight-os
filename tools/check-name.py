"""Before tagging, check the proposed codename against published releases."""
import json, subprocess, sys
name=sys.argv[1].strip().casefold()
titles=json.loads(subprocess.check_output(['gh','release','list','--limit','1000','--json','name']))
if not name or any(t['name'].split('·')[-1].strip().casefold()==name for t in titles):
    sys.exit('Empty or duplicate codename')
