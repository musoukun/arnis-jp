# The buttons of floors on the list are lit, in the car and at the doors.
execute as @e[type=block_display,tag=arnis.lift_lamp] if score @s arnis.lift = #l_id arnis run function arnis:lift_jp/lamp
